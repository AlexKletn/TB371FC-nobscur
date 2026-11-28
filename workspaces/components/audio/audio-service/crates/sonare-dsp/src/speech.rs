//! Усиление речи.
//!
//! У стока это `de_*` - «усилитель диалога», три величины: включение, сила
//! (4…6 из профилей) и приглушение прочего (везде 0). Самого алгоритма разбор не
//! дал - только эти три ручки. Значит пишем свой, от смысла.
//!
//! ## Что делаем и чего не делаем
//!
//! ⚠️ Правим **только середину**, `(Л+П)/2`, а не оба канала целиком.
//!
//! Речь в стерео почти всегда посредине: голос сводят в центр, а музыку и шумы
//! разводят по краям. Подъём середины поднимает диалог и **не трогает** того, что
//! разведено, - тогда как подъём обоих каналов осветлял бы всё подряд, включая
//! тарелки и струнные. Это же и вдвое дешевле: правящее звено одно, а не два.
//!
//! ```text
//!     Л,П -> середина и края -> [обнаружение речи] -> подъём середины -> Л,П
//! ```
//!
//! ## Как узнаём речь
//!
//! Двумя признаками сразу, потому что каждый по отдельности врёт:
//!
//! * **Доля полосы речи.** У речи почти вся энергия в 300…3400 Гц. У музыки
//!   есть и низ, и верх, так что доля выходит заметно меньше.
//! * **Слоговая изменчивость.** Речь дышит: слоги идут с частотой 2…8 Гц, и
//!   огибающая ходит глубоко. Выдержанный звук - орган, гул, шум - так не умеет.
//!
//! ⚠️ Одной доли мало: узкополосная музыка (гитара, скрипка) попала бы под неё.
//! ⚠️ Одной изменчивости мало: ударные дают ту же глубину, но по всему спектру.
//! Речь - это когда **оба** признака сразу.
//!
//! ## Почему уверенность, а не «да/нет»
//!
//! ⚠️ Обнаружитель у нас грубый, тюнить его не на чем. Значит он не должен
//! **решать** - он должен **взвешивать**: отдаёт 0…1, и на это домножается
//! подъём. Ошибись он на музыке - выйдет не резкий скачок, а лёгкая окраска.
//!
//! ⚠️ Отпускает медленнее, чем берёт: между словами уверенность не должна
//! проваливаться, иначе подъём задышит в такт речи и это будет слышно.

use biquad::Type;

use crate::filter::{self, BUTTERWORTH, Section};

/// Как часто пересчитывать подъём, отсчётов при 48 кГц (около 10 мс).
///
/// ⚠️ Чаще, чем у сведения к цели (30 мс): речь меняется быстрее спектра.
const RECOMPUTE_STEP: usize = 480;

/// Доля полосы речи, ниже которой это точно не речь.
///
/// ⚠️ Числа не из стока - их там нет. Взяты из того, как ведут себя сигналы:
/// у чистой речи доля около единицы, у широкополосной музыки - около трети.
/// Между ними и положен переход.
const RATIO_NET: f32 = 0.45;
/// Доля, выше которой признак засчитывается полностью.
const RATIO_YES: f32 = 0.75;

/// Глубина слоговой изменчивости, ниже которой это выдержанный звук.
const DEPTH_NET: f32 = 0.10;
/// Глубина, выше которой признак засчитывается полностью.
const DEPTH_YES: f32 = 0.30;

/// Настройка усиления речи.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeechSettings {
    pub enabled: bool,
    /// Сила, 0..1. Единица - полный подъём.
    pub amount: f32,
    /// Насколько приглушать края под речь, 0..1.
    ///
    /// ⚠️ У стока это `ducking`, и во всех восьми профилях он **ноль**. У нас
    /// тоже ноль по умолчанию: приглушение сужает картину, а мы её расширяем.
    pub ducking: f32,
    /// Нижняя граница полосы речи, Гц.
    pub bass: f32,
    /// Верхняя граница полосы речи, Гц.
    pub treble: f32,
    /// Где поднимать, Гц. Согласные - там, и разборчивость держится на них.
    pub center: f32,
    /// Добротность подъёма: широкий горб, а не звонкий.
    pub q: f32,
    /// Подъём при полной силе и полной уверенности, дБ.
    pub boost_db: f32,
}

impl Default for SpeechSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.0,
            ducking: 0.0,
            bass: 300.0,
            treble: 3400.0,
            center: 2200.0,
            q: 0.9,
            boost_db: 8.0,
        }
    }
}

/// Усиление речи.
pub struct Speech {
    enabled: bool,
    amount: f32,
    ducking: f32,
    boost_db: f32,
    center: f32,
    q: f32,
    sample_rate: f32,

    /// Полоса речи: срез снизу и сверху. Работает по середине.
    highpass: Section,
    lowpass: Section,
    /// Подъём середины. Коэффициенты меняются на ходу.
    boost: Section,

    /// Быстрая огибающая полосы речи.
    envelope_speech: f32,
    /// Быстрая огибающая всего.
    envelope_total: f32,
    /// Медленное среднее огибающей речи - опора для слоговой изменчивости.
    mean_speech: f32,
    /// Сглаженное отклонение от этого среднего.
    deviation: f32,

    /// Насколько сейчас похоже на речь, 0..1.
    confidence: f32,
    /// Какой подъём сейчас выставлен в звене, дБ. Чтобы не пересчитывать зря.
    applied_db: f32,

    samples_to_recompute: usize,
    fast: f32,
    slow: f32,
    smoothing: f32,
    attack: f32,
    release: f32,
}

impl Speech {
    pub fn new(n: &SpeechSettings, sample_rate: f32) -> Self {
        let fd = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };

        Self {
            enabled: n.enabled && n.amount > 0.0,
            amount: n.amount.clamp(0.0, 1.0),
            ducking: n.ducking.clamp(0.0, 1.0),
            boost_db: n.boost_db,
            center: n.center,
            q: n.q,
            sample_rate: fd,

            // ⚠️ Полосу речи берём парой срезов, а не одним полосовым звеном:
            // полоса широкая (300…3400 - это больше трёх октав), и у полосового
            // звена такой ширины добротность вышла бы 0,33 - склоны настолько
            // пологие, что в «полосу речи» попал бы весь спектр.
            highpass: filter::build(Type::HighPass, fd, n.bass, BUTTERWORTH),
            lowpass: filter::build(Type::LowPass, fd, n.treble, BUTTERWORTH),
            boost: filter::build(Type::PeakingEQ(0.0), fd, n.center, n.q),

            envelope_speech: 0.0,
            envelope_total: 0.0,
            mean_speech: 0.0,
            deviation: 0.0,

            confidence: 0.0,
            applied_db: 0.0,

            samples_to_recompute: RECOMPUTE_STEP,
            // Быстрая огибающая: слышим слог, а не отдельный период.
            fast: constant(0.020, fd),
            // Опора для изменчивости: несколько слогов.
            slow: constant(0.400, fd),
            smoothing: constant(0.150, fd),
            // ⚠️ Отпускаем впятеро медленнее, чем берём: между словами уверенность
            // не должна проваливаться, иначе подъём задышит в такт речи.
            //
            // ⚠️ Считаны на ЧАСТОТУ ПЕРЕСЧЁТА, а не на частоту отсчётов: эти две
            // скорости применяются раз в блок. Сперва я взял их как остальные,
            // на отсчёт, - и постоянная времени вышла в 480 раз длиннее
            // задуманной: 48 секунд вместо 0,1. Признаки при этом считались
            // верно (доля 0,83, глубина 0,66 - речь узнана), а уверенность за две
            // секунды дошла лишь до 0,04.
            attack: constant(0.100, fd / RECOMPUTE_STEP as f32),
            release: constant(0.500, fd / RECOMPUTE_STEP as f32),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Насколько сейчас похоже на речь, 0..1. Для испытаний и показа.
    pub fn confidence(&self) -> f32 {
        self.confidence
    }

    /// Признаки: доля полосы речи и слоговая глубина. Для испытаний.
    pub fn features(&self) -> (f32, f32) {
        let ratio = if self.envelope_total > 1e-6 {
            self.envelope_speech / self.envelope_total
        } else {
            0.0
        };
        let depth = if self.mean_speech > 1e-6 {
            self.deviation / self.mean_speech
        } else {
            0.0
        };
        (ratio, depth)
    }

    /// Какой подъём сейчас выставлен, дБ. Для испытаний и показа.
    ///
    /// ⚠️ Не путать с `boost_db` в настройке: там ПРЕДЕЛ подъёма, здесь -
    /// нынешнее его значение, то есть предел, умноженный на силу и уверенность.
    pub fn applied_boost_db(&self) -> f32 {
        self.applied_db
    }

    /// Сменить силу и приглушение на ходу. Без пересборки звеньев.
    pub fn set_amount(&mut self, amount: f32, ducking: f32) {
        if amount.is_finite() {
            self.amount = amount.clamp(0.0, 1.0);
            self.enabled = self.amount > 0.0;
        }
        if ducking.is_finite() {
            self.ducking = ducking.clamp(0.0, 1.0);
        }
    }

    /// Обработать пару каналов на месте.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.enabled {
            return;
        }
        let n = left.len().min(right.len());

        // Насколько приглушать края при полной уверенности.
        // ⚠️ Не в ноль даже при единице: края в ноль - это моно, а моно из
        // приглушения получаться не должно.
        let ducking_limit = 0.5 * self.ducking;

        for i in 0..n {
            let mid = (left[i] + right[i]) * 0.5;
            let side = (left[i] - right[i]) * 0.5;

            self.observe(mid);

            self.samples_to_recompute -= 1;
            if self.samples_to_recompute == 0 {
                self.samples_to_recompute = RECOMPUTE_STEP;
                self.recompute();
            }

            let boosted = filter::run(&mut self.boost, mid);
            let side = side * (1.0 - ducking_limit * self.confidence);

            left[i] = boosted + side;
            right[i] = boosted - side;
        }
    }

    /// Накопить признаки по одному отсчёту середины.
    fn observe(&mut self, mid: f32) {
        let v_band = filter::run(&mut self.lowpass, filter::run(&mut self.highpass, mid)).abs();
        let total = mid.abs();

        self.envelope_speech += (v_band - self.envelope_speech) * self.fast;
        self.envelope_total += (total - self.envelope_total) * self.fast;

        self.mean_speech += (self.envelope_speech - self.mean_speech) * self.slow;
        let otklonilos = (self.envelope_speech - self.mean_speech).abs();
        self.deviation += (otklonilos - self.deviation) * self.smoothing;
    }

    /// Пересчитать уверенность и подъём.
    fn recompute(&mut self) {
        // ⚠️ Порог тишины не нужен отдельно: на тишине обе огибающие около нуля,
        // доля выходит из деления малого на малое - потому и защищаемся здесь,
        // отдавая ноль, а не случайное число.
        let ratio = if self.envelope_total > 1e-6 {
            (self.envelope_speech / self.envelope_total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let depth = if self.mean_speech > 1e-6 {
            (self.deviation / self.mean_speech).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // ⚠️ Признаки ПЕРЕМНОЖАЮТСЯ, а не складываются: речь - это когда оба
        // сразу. Сложи их - и выдержанный узкополосный звук набрал бы половину.
        let wanted = smooth(ratio, RATIO_NET, RATIO_YES) * smooth(depth, DEPTH_NET, DEPTH_YES);

        let rate = if wanted > self.confidence {
            self.attack
        } else {
            self.release
        };
        self.confidence += (wanted - self.confidence) * rate;

        let needed_db = self.boost_db * self.amount * self.confidence;

        // ⚠️ Пересобираем звено, только если подъём заметно уехал: пересчёт
        // коэффициентов - это синусы и корни, а зовут его сто раз в секунду.
        if (needed_db - self.applied_db).abs() < 0.05 {
            return;
        }
        self.applied_db = needed_db;

        let coeffs = filter::coefficients(
            Type::PeakingEQ(needed_db),
            self.sample_rate,
            self.center,
            self.q,
        );
        filter::replace(&mut self.boost, coeffs);
    }
}

/// Плавный переход от 0 к 1 между двумя порогами.
///
/// ⚠️ Плавный, а не ступенька: на границе ступенька дребезжала бы, включая и
/// выключая подъём по шуму измерения.
fn smooth(value: f32, net: f32, yes: f32) -> f32 {
    // ⚠️ Не-числа отсеиваем явно: сравнение с ними всегда ложно, и без проверки
    // мы бы делили на не-число молча.
    if net.is_nan() || yes.is_nan() || yes <= net {
        return 0.0;
    }
    let t = ((value - net) / (yes - net)).clamp(0.0, 1.0);
    // Сглаживание Эрмита: производная на концах нулевая, стыков не слышно.
    t * t * (3.0 - 2.0 * t)
}

/// Скорость сглаживания по постоянной времени в секундах.
fn constant(seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 || sample_rate <= 0.0 {
        return 1.0;
    }
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

#[cfg(test)]
#[path = "speech.tests.rs"]
mod tests;
