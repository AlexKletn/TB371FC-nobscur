//! Цепь обработки: две входных дорожки в четыре выходных.
//!
//! Единственное, что здесь есть своего, - порядок ступеней и рабочие буферы. Вся
//! работа в самих ступенях.
//!
//! ⚠️ Почему такой порядок:
//!
//!   * **синтез низа - до разведения.** После разведения его пришлось бы считать
//!     четырежды вместо одного раза, причём с одинаковым итогом: разведение только
//!     раздаёт каналы, а низ всё равно складывается в один;
//!   * **разнос низа - до подъёма низа.** Подъём меряет запас по наибольшему из
//!     каналов и должен видеть то, что разнос добавил в разность;
//!   * **подъём низа - сразу за синтезом низа.** Синтез порождает гармоники в
//!     94…469 Гц, подъём стоит там же и поднимает их вместе с настоящим низом.
//!     И до виртуализации: та подмешивает в каждый канал соседний, после чего
//!     запас считался бы не по тому сигналу;
//!   * **виртуализация - тоже до разведения.** Подавление перекрёстных путей
//!     считается для пары, а пары у нас несут одно и то же;
//!   * **усиление речи - после виртуализации, но до разведения.** Виртуализация
//!     вычитает из каждого канала соседний, то есть уменьшает середину, а речь
//!     живёт именно в середине: поставь её раньше - и подъём тут же срезался бы.
//!     А до разведения потому же, почему и всё парное: пары несут одно и то же;
//!   * **высота - после разведения.** Ей нужны все четыре канала: верхняя пара
//!     и нижняя. По горизонтали хватало пары, по высоте - нет;
//!   * **выравнивание - после всего.** Оно правит то, что уйдёт в динамик, а
//!     значит должно видеть уже всё, что туда попадёт;
//!   * **поворот - последним.** Он только переставляет позиции, и потому достаётся
//!     бесплатно: перестановка делается тем же копированием, которым итог и так
//!     выкладывается наружу.

use crate::band::Band;
use crate::bass_boost::BassBoost;
use crate::bass_synth::BassSynth;
use crate::equalizer::Equalizer;
use crate::height::Height;
use crate::ieq::Ieq;
use crate::loudness::{Loudness, LoudnessSettings};
use crate::matrix::Matrix;
use crate::rotation::Rotation;
use crate::settings::Settings;
use crate::shuffler::Shuffler;
use crate::speech::Speech;
use crate::virtualizer::Virtualizer;
use crate::{INPUTS, OUTPUTS};

/// Цепь обработки.
pub struct Chain {
    sample_rate: f32,
    pregain: f32,
    bass_synth: BassSynth,
    matrix: Matrix,
    ieq: Ieq,
    bass_boost: BassBoost,
    shuffler: Shuffler,
    speech: Speech,
    virtualizer: Virtualizer,
    height: Height,
    loudness: Loudness,
    equalizer: [Equalizer; OUTPUTS],
    permutation: [usize; OUTPUTS],
    /// Изменяемая копия входа: предусиление и синтез низа правят на месте.
    input: [Vec<f32>; INPUTS],
    /// Четыре канала после разведения.
    work: [Vec<f32>; OUTPUTS],
}

impl Chain {
    pub fn new(n: &Settings, sample_rate: f32) -> Self {
        let fd = sample_rate;

        Self {
            sample_rate: fd,
            pregain: n.pregain(),
            bass_synth: BassSynth::new(&n.bass_synth, fd),
            matrix: n.matrix,
            ieq: Ieq::new(&n.ieq, fd),
            bass_boost: BassBoost::new(&n.bass_boost, fd),
            shuffler: Shuffler::new(&n.shuffler, fd),
            speech: Speech::new(&n.speech, fd),
            virtualizer: Virtualizer::new(&n.virtualizer, n.geometry.crosstalk_delay_us(), fd),
            height: Height::new(&n.height, fd),
            loudness: Loudness::new(&n.loudness, fd),
            equalizer: core::array::from_fn(|i| Equalizer::new(&n.equalizer[i], fd)),
            permutation: n.rotation.permutation(),
            input: core::array::from_fn(|_| Vec::new()),
            work: core::array::from_fn(|_| Vec::new()),
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Сменить поворот, не пересобирая цепь.
    ///
    /// ⚠️ Дёшево и без щелчка: перестановка применяется при выкладывании итога, а
    /// состояние фильтров при этом не трогается.
    pub fn set_rotation(&mut self, p: Rotation) {
        self.permutation = p.permutation();
    }

    /// Сменить предусиление.
    pub fn set_pregain(&mut self, times: f32) {
        if times.is_finite() && times >= 0.0 {
            self.pregain = times;
        }
    }

    /// Пересчитать полосы одного канала, не сбрасывая состояние фильтров.
    ///
    /// ⚠️ Дёшево и без щелчка - для того выравнивание и устроено так, чтобы
    /// звенья жили всё время работы. Поправки подбирают на слух, а значит крутить
    /// их будут часто.
    pub fn set_bands(&mut self, channel: usize, bands: &[Band]) {
        if let Some(v) = self.equalizer.get_mut(channel) {
            v.update(bands, self.sample_rate);
        }
    }

    /// Включить или выключить синтез низа.
    pub fn set_bass_synth(&mut self, enabled: bool, level_times: f32) {
        self.bass_synth.set_enabled(enabled);
        self.bass_synth.set_overall(level_times);
    }

    /// Сменить силу и цель сведения спектра.
    /// Насколько сейчас похоже на речь, 0..1, и какой подъём выставлен, дБ.
    ///
    /// ⚠️ Наружу нужно для отладочного доклада: обнаружитель речи - единственная
    /// ступень, которая решает сама, и проверить её со стороны иначе нечем.
    pub fn speech_now(&self) -> (f32, f32) {
        (self.speech.confidence(), self.speech.applied_boost_db())
    }

    /// Уровень низа, который видит ступень, и её нынешний подъём, дБ.
    pub fn bass_boost_now(&self) -> (f32, f32) {
        (
            self.bass_boost.bass_level_db(),
            self.bass_boost.applied_boost_db(),
        )
    }

    /// Сила разноса низа.
    pub fn set_shuffler(&mut self, amount: f32) {
        self.shuffler.set_amount(amount);
    }

    /// Сила подъёма низа.
    pub fn set_bass_boost(&mut self, amount: f32) {
        self.bass_boost.set_amount(amount);
    }

    /// Сила усиления речи и приглушения прочего.
    pub fn set_speech(&mut self, amount: f32, ducking: f32) {
        self.speech.set_amount(amount, ducking);
    }

    pub fn set_ieq(&mut self, amount: f32, target_db: &[f32; crate::ieq::BANDS]) {
        self.ieq.set(amount, target_db);
    }

    /// Сменить силу виртуализации.
    pub fn set_virtualizer(&mut self, amount: f32) {
        self.virtualizer.set_amount(amount);
    }

    /// Сменить высоту: силу и долю рассеянного, уводимого вверх.
    pub fn set_vysotu(&mut self, amount: f32, diffuse: f32) {
        self.height.set_amount(amount, diffuse);
    }

    /// Сменить равногромкость: силу и нынешний уровень прослушивания.
    ///
    /// ⚠️ Уровень приходит снаружи, от службы: она читает поле VOL усилителей.
    /// Обработка сама знать его не может.
    pub fn set_loudness(&mut self, n: &LoudnessSettings) {
        self.loudness.set(n);
    }

    /// Пересобрать ступени целиком - когда изменилось то, что ручками не задаётся.
    ///
    /// ⚠️ Отводит память и **сбрасывает** состояние фильтров. Звать только вне
    /// звукового потока: между кадрами это слышно, а отвод памяти там ещё и опасен.
    /// Для ручек есть `set_bass_synth` и `set_virtualizer` - они не отводят.
    pub fn peresobrat_stages(&mut self, n: &Settings) {
        let fd = self.sample_rate;
        self.bass_synth = BassSynth::new(&n.bass_synth, fd);
        self.virtualizer = Virtualizer::new(&n.virtualizer, n.geometry.crosstalk_delay_us(), fd);
        self.height = Height::new(&n.height, fd);
        self.loudness = Loudness::new(&n.loudness, fd);
        self.matrix = n.matrix;
        self.ieq = Ieq::new(&n.ieq, fd);
        self.bass_boost = BassBoost::new(&n.bass_boost, fd);
        self.shuffler = Shuffler::new(&n.shuffler, fd);
        self.speech = Speech::new(&n.speech, fd);
        // Заново заведённому синтезу низа нужен свой рабочий буфер того же
        // размера, что уже отведён остальным.
        self.bass_synth.reserve(self.input[0].len());
    }

    /// Отвести буферы под кадр не больше `samples`.
    ///
    /// ⚠️ Звать до начала работы. Отводить память в потоке реального времени
    /// нельзя: она может отобрать время у обработки и дать провал в звуке.
    pub fn reserve(&mut self, samples: usize) {
        for b in &mut self.input {
            if b.len() < samples {
                b.resize(samples, 0.0);
            }
        }
        for b in &mut self.work {
            if b.len() < samples {
                b.resize(samples, 0.0);
            }
        }
        self.bass_synth.reserve(samples);
    }

    /// Обработать кадр.
    ///
    /// Длина итога - наименьшая из всех переданных буферов. Лишнее не трогается.
    pub fn process(&mut self, input: [&[f32]; INPUTS], output: &mut [&mut [f32]]) {
        let mut n = input.iter().map(|b| b.len()).min().unwrap_or(0);
        for b in output.iter() {
            n = n.min(b.len());
        }
        if n == 0 || output.len() < OUTPUTS {
            return;
        }
        self.reserve(n);

        // Предусиление заодно снимает копию: дальше правим на месте.
        for (dest, source) in self.input.iter_mut().zip(input.iter()) {
            for (slot, &sample) in dest[..n].iter_mut().zip(&source[..n]) {
                *slot = sample * self.pregain;
            }
        }

        {
            let (left, right) = self.input.split_at_mut(1);
            self.bass_synth
                .process(&mut left[0][..n], &mut right[0][..n]);
            // ⚠️ Виртуализация ДО разведения, по той же причине, что и низ:
            // обе пары получают одно и то же, считать дважды незачем.
            // ⚠️ Подъём низа СРАЗУ ЗА синтезом: синтез порождает гармоники в
            // 94…469 Гц, подъём стоит там же и поднимает их вместе с настоящим
            // низом. Поставь его после виртуализации - она бы уже подмешала в
            // каждый канал соседний, и запас считался бы не по тому сигналу.
            // ⚠️ Разнос низа ДО подъёма низа: подъём меряет запас по наибольшему
            // из каналов и должен увидеть то, что мы добавили в разность. После
            // него защита считала бы запас по сигналу, которого уже нет.
            self.shuffler.process(&mut left[0][..n], &mut right[0][..n]);

            self.bass_boost
                .process(&mut left[0][..n], &mut right[0][..n]);

            self.virtualizer
                .process(&mut left[0][..n], &mut right[0][..n]);
            // ⚠️ Сведение к цели - тоже до разведения: форма спектра у пары
            // одна, а правящих звеньев вдвое меньше.
            self.ieq.process(&mut left[0][..n], &mut right[0][..n]);

            // ⚠️ Речь ПОСЛЕ виртуализации, а не до. Виртуализация вычитает из
            // каждого канала соседний, то есть уменьшает середину - а речь
            // именно в середине. Поставь усиление речи раньше - и подъём был бы
            // тут же частично срезан.
            self.speech.process(&mut left[0][..n], &mut right[0][..n]);
        }

        self.matrix
            .spread(&self.input[0][..n], &self.input[1][..n], &mut self.work);

        // ⚠️ Высота - ПОСЛЕ разведения: ей нужны все четыре канала, верхняя пара
        // и нижняя. И ДО выравнивания: то правит уже готовое к отправке.
        self.height.process(&mut self.work, n);

        // ⚠️ Равногромкость - ПЕРЕД выравниванием: она возвращает то, что слух
        // теряет на тихом, а выравнивание правит уже готовое к отправке.
        self.loudness.process(&mut self.work, n);

        for (v, buffer) in self.equalizer.iter_mut().zip(self.work.iter_mut()) {
            v.process(&mut buffer[..n]);
        }

        // ⚠️ Поворот применяется здесь: очередной канал уходит в ту позицию кадра,
        // которую задала перестановка. Соответствие позиций динамикам измерено на
        // устройстве, разбор - spec/04-amps-registry.md.
        for (buffer, &position) in self.work.iter().zip(&self.permutation) {
            output[position][..n].copy_from_slice(&buffer[..n]);
        }
    }
}

#[cfg(test)]
#[path = "chain.tests.rs"]
mod tests;
