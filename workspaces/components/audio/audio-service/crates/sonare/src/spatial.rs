//! Сам обработчик: связка цепи с портами хоста.

use sonare_dsp::band::GRID;
use sonare_dsp::{Chain, Rotation, Settings};
use sonare_ladspa::{Descriptor, Ports, Processor};

use crate::ports;

/// Наибольший кадр, под который отводим буферы заранее.
///
/// ⚠️ Отвести с запасом надо до начала работы: отвод памяти в звуковом потоке
/// может отобрать время у обработки и дать провал в звуке. PipeWire на этом
/// устройстве работает кадрами по 1024 отсчёта и меньше; 16384 - запас на все
/// мыслимые настройки.
const FRAME_HEADROOM: usize = 16_384;

/// Пределы частоты дискретизации, при которых берёмся работать.
const FREQ_MIN: f64 = 8_000.0;
const FREQ_MAX: f64 = 768_000.0;

pub struct Spatial {
    chain: Chain,
    settings: Settings,
    /// Прошлые значения полос: пересчитываем звенья только когда их покрутили.
    previous_bands: [f32; GRID.len()],
    /// Наблюдение для разового отчёта в журнал.
    observation: Observation,
}

/// Копилка для разового отчёта: наибольшее за первые секунды со звуком.
///
/// ⚠️ Копить, а не брать первый попавшийся кадр. Первая же попытка сделать
/// «попроще» - отчёт на первом кадре с сигналом - обманула нас дважды: у любой
/// записи начало плавно нарастает, и в отчёт попадал уровень нарастания, а не
/// установившийся. Мы по нему успели вывести несуществующую потерю в 28 раз.
#[derive(Default)]
struct Observation {
    reported: bool,
    frames: u32,
    peak_input: f32,
    peak_output: f32,
    /// Кадров с прошлого доклада об обнаружителе речи.
    frames_speech: u32,
}

/// Сколько кадров копить перед отчётом. При 1024 отсчётах и 48 кГц это ~2 секунды.
const FRAMES_BEFORE_REPORT: u32 = 96;

/// Ниже этого кадр считается пустым и в копилку не идёт.
const SILENCE_THRESHOLD: f32 = 1e-5;

impl Processor for Spatial {
    fn descriptor() -> Descriptor {
        ports::descriptor()
    }

    fn new(sample_rate: f64) -> Option<Self> {
        if !(FREQ_MIN..=FREQ_MAX).contains(&sample_rate) {
            return None;
        }

        // ⚠️ Настройка читается ЗДЕСЬ, при заведении, а не в работе: чтение с
        // диска в звуковом потоке недопустимо.
        let mut settings = Settings::default();
        let (source, report) = crate::config_file::read(&mut settings);
        rasskazat_o_nastrojke(&settings, source.as_deref(), &report);

        Some(Self::with_settings(settings, sample_rate))
    }

    fn read(&mut self, p: &mut Ports<'_>) {
        self.take_knobs(p);

        let input = [p.input(ports::INPUT_L), p.input(ports::INPUT_R)];

        // Нет всех четырёх выходов - молчим. Писать некуда, а падать нельзя.
        let Some(mut outputs) = p.outputs(ports::OUTPUTS) else {
            return;
        };

        self.chain.process(input, &mut outputs);

        // ⚠️ Отчёт ПОСЛЕ обработки и по накопленному, а не по первому кадру.
        let n = &mut self.observation;
        if !n.reported {
            let peak = |b: &[f32]| b.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            let peak_input = peak(input[0]).max(peak(input[1]));

            if peak_input > SILENCE_THRESHOLD {
                n.frames += 1;
                n.peak_input = n.peak_input.max(peak_input);
                n.peak_output = n
                    .peak_output
                    .max(outputs.iter().map(|b| peak(b)).fold(0.0f32, f32::max));

                if n.frames >= FRAMES_BEFORE_REPORT {
                    n.reported = true;
                    report(p, n.peak_input, n.peak_output, n.frames);
                }
            }
        }

        // ⚠️ Об обнаружителе речи докладываем ПОВТОРНО, а не разово: он решает
        // сам и меняется во времени, так что одного снимка мало - надо видеть
        // след. Только под той же переменной среды и только когда ручка поднята.
        let n = &mut self.observation;
        n.frames_speech += 1;
        if n.frames_speech >= FRAMES_BEFORE_REPORT {
            n.frames_speech = 0;
            report_adaptive_stages(p, &self.chain);
        }
    }
}

impl Spatial {
    fn with_settings(settings: Settings, sample_rate: f64) -> Self {
        let mut chain = Chain::new(&settings, sample_rate as f32);
        chain.reserve(FRAME_HEADROOM);

        Self {
            chain,
            settings,
            previous_bands: [0.0; GRID.len()],
            observation: Observation::default(),
        }
    }

    /// Снять значения ручек и приложить их к цепи.
    ///
    /// ⚠️ Ничего не отводит и не пересобирает: всё, что задаётся ручками, цепь
    /// умеет менять на месте. Иначе движение ручки означало бы отвод памяти в
    /// звуковом потоке.
    fn take_knobs(&mut self, p: &Ports<'_>) {
        // ⚠️ Пределы прикладываем ко ВСЕМУ, что пришло снаружи, а не только к
        // полосам. Объявленный предел - это подсказка хосту, а не обещание с его
        // стороны: он вправе прислать что угодно. Неограниченное предусиление -
        // самая опасная из ручек: множитель считается как 10^(дБ/20), и один
        // неверный отсчёт превращает звук в тишину или в рёв.
        let pregain_db = p
            .control(ports::PREGAIN, 0.0)
            .clamp(-ports::GAIN_LIMIT, ports::GAIN_LIMIT);
        self.chain.set_pregain(v_times(pregain_db));

        let bass_synth_on = p.control(ports::BASS_SYNTH, 0.0) >= 0.5;
        let bass_synth_level = v_times(
            p.control(ports::BASS_SYNTH_LEVEL, 0.0)
                .clamp(-ports::GAIN_LIMIT, ports::GAIN_LIMIT),
        );
        self.chain.set_bass_synth(bass_synth_on, bass_synth_level);

        let virtualizer = if self.settings.geometry.sane() {
            p.control(ports::VIRTUALIZER, 0.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.chain.set_virtualizer(virtualizer);
        // ⚠️ Доля рассеянного ручкой не задаётся: она из настройки, как и всё
        // померенное. Одна ручка вместо двух.
        self.chain.set_vysotu(
            p.control(ports::HEIGHT, 0.0).clamp(0.0, 1.0),
            self.settings.height.diffuse,
        );

        let rotation = p.control(ports::ROTATION, 0.0);
        self.chain
            .set_rotation(Rotation::from_number(rotation.round() as i32));

        // ⚠️ Уровень прослушивания приходит от службы, а не от человека: она
        // читает поле VOL усилителей. Обработка сама его знать не может.
        self.settings.loudness.enabled = true;
        self.settings.loudness.amount = p.control(ports::LOUDNESS, 0.0).clamp(0.0, 1.0);
        self.settings.loudness.level_db = p
            .control(ports::LEVEL, ports::LEVEL_MAX)
            .clamp(ports::LEVEL_MIN, ports::LEVEL_MAX);
        let r = self.settings.loudness;
        self.chain.set_loudness(&r);

        self.chain
            .set_shuffler(p.control(ports::SHUFFLER, 0.0).clamp(0.0, 1.0));

        self.chain
            .set_bass_boost(p.control(ports::BASS_BOOST, 0.0).clamp(0.0, 1.0));

        self.chain.set_speech(
            p.control(ports::SPEECH, 0.0).clamp(0.0, 1.0),
            p.control(ports::DUCKING, 0.0).clamp(0.0, 1.0),
        );

        // ⚠️ Цель берётся из настройки, а не из портов: это профиль звучания.
        self.chain.set_ieq(
            p.control(ports::IEQ, 0.0).clamp(0.0, 1.0),
            &self.settings.ieq.target_db,
        );

        self.take_bands(p);
    }

    /// Полосы - только если их и правда покрутили.
    ///
    /// ⚠️ Пересчёт коэффициентов на восемьдесят звеньев не то чтобы дорог, но
    /// делать его на каждый кадр незачем: ручки стоят на месте почти всегда.
    fn take_bands(&mut self, p: &Ports<'_>) {
        let mut changed = false;

        for (id, previous) in self.previous_bands.iter_mut().enumerate() {
            let db = p
                .control(ports::FIRST_BAND + id, 0.0)
                .clamp(-ports::BAND_LIMIT, ports::BAND_LIMIT);

            if db != *previous {
                *previous = db;
                changed = true;
            }
        }

        if !changed {
            return;
        }

        // ⚠️ Кривая пока **общая на все четыре канала**: своих поканальных поправок
        // ещё нет, их надо померить. Когда появятся - разойдутся здесь, а раскладка
        // портов уже к этому готова (цепь принимает полосы по каналу отдельно).
        for channel in &mut self.settings.equalizer {
            for (band, &db) in channel.iter_mut().zip(&self.previous_bands) {
                band.gain_db = db;
            }
        }

        for channel in 0..sonare_dsp::OUTPUTS {
            self.chain
                .set_bands(channel, &self.settings.equalizer[channel]);
        }
    }

    /// Полосы, как они сейчас заданы. Для испытаний.
    #[cfg(test)]
    fn bands(&self) -> &[sonare_dsp::Band] {
        &self.settings.equalizer[0]
    }
}

/// Рассказать, что решили ступени, которые решают сами.
///
/// ⚠️ Таких у нас две - усиление речи и подъём низа. Обе смотрят на сигнал и
/// выбирают, сколько дать; со стороны их не проверить ничем, кроме такого
/// доклада. Прочие ступени делают ровно то, что сказано ручкой.
///
/// ⚠️ Раз в две секунды, а не на каждом кадре: писать в потоке реального времени
/// дорого. И только когда ручка поднята - иначе журнал засорялся бы нулями.
fn report_adaptive_stages(p: &Ports<'_>, chain: &Chain) {
    if std::env::var_os("SONARE_SPATIAL_DEBUG").is_none() {
        return;
    }

    let speech_amount = p.control(ports::SPEECH, 0.0);
    if speech_amount > 0.0 {
        let (confidence, boost_db) = chain.speech_now();
        eprintln!(
            "sonare: речь - сила {speech_amount:.2}, уверенность {confidence:.3}, \
             подъём {boost_db:.2} дБ"
        );
    }

    let sila_bass = p.control(ports::BASS_BOOST, 0.0);
    if sila_bass > 0.0 {
        let (level_db, boost_db) = chain.bass_boost_now();
        eprintln!(
            "sonare: низ - сила {sila_bass:.2}, уровень {level_db:.1} дБ, \
             подъём {boost_db:.2} дБ"
        );
    }
}

/// Один раз рассказать в журнал, что обработчик получил и что отдал.
///
/// ⚠️ Зовётся ровно один раз за всё время работы, на первом кадре с сигналом.
/// Писать в потоке реального времени на каждом кадре нельзя.
///
/// ⚠️ Заведено не «на всякий случай», а по нужде: когда звук пропал, вопрос
/// «что вообще дошло до плагина и что он отдал» оказался единственным, на
/// который нечем было ответить. Числа снаружи мы видели, а внутри - нет.
fn report(p: &Ports<'_>, peak_input: f32, peak_output: f32, frames: u32) {
    if std::env::var_os("SONARE_SPATIAL_DEBUG").is_none() {
        return;
    }

    eprintln!(
        "sonare: кадр {} отсчётов, накоплено за {} кадров; \
         пик входа {:.6}; пик выхода {:.6}; отношение {:.4}",
        p.samples(),
        frames,
        peak_input,
        peak_output,
        if peak_input > 0.0 {
            peak_output / peak_input
        } else {
            0.0
        },
    );

    eprintln!(
        "sonare: предусиление {:.2} дБ, низы {}, уровень {:.2} дБ, \
         виртуализация {:.2}, высота {:.2}, поворот {:.0}",
        p.control(ports::PREGAIN, 0.0),
        p.control(ports::BASS_SYNTH, 0.0) >= 0.5,
        p.control(ports::BASS_SYNTH_LEVEL, 0.0),
        p.control(ports::VIRTUALIZER, 0.0),
        p.control(ports::HEIGHT, 0.0),
        p.control(ports::ROTATION, 0.0),
    );
}

/// Рассказать в журнал, откуда взялась настройка и что из неё вышло.
///
/// ⚠️ Жалобы на непонятые строки печатаются ВСЕГДА, а не по переменной среды:
/// человек написал строку, она не применилась - об этом надо сказать. Молчание
/// здесь хуже многословия.
fn rasskazat_o_nastrojke(
    n: &Settings,
    source: Option<&std::path::Path>,
    report: &crate::config_file::Report,
) {
    for complaint in &report.complaints {
        eprintln!("sonare: настройка: {complaint}");
    }

    if std::env::var_os("SONARE_SPATIAL_DEBUG").is_none() {
        return;
    }

    match source {
        Some(path) => eprintln!(
            "sonare: настройка из {}, принято величин {}",
            path.display(),
            report.accepted
        ),
        None => eprintln!("sonare: настройки нет, действуют умолчания"),
    }

    let r = &n.geometry;
    eprintln!(
        "sonare: размещение {:.0}x{:.0} мм на {:.0} мм -> \
         угол {:.1}°, задержка {:.1} мкс, для подавления {}",
        r.horizontal_mm,
        r.vertical_mm,
        r.distance_mm,
        r.horizontal_angle(),
        r.crosstalk_delay_us(),
        if r.suits_cancellation() {
            "годится"
        } else {
            "ШИРОКОВАТО"
        },
    );
}

/// Децибелы в разы.
fn v_times(db: f32) -> f32 {
    if db.is_finite() {
        10f32.powf(db / 20.0)
    } else {
        1.0
    }
}

#[cfg(test)]
#[path = "spatial.tests.rs"]
mod tests;
