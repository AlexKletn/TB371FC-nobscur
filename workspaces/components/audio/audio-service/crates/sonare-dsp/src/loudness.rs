//! Равногромкость: поправка на то, что тихое слышится глуше по краям.
//!
//! ## В чём дело
//!
//! Слух неравномерен, и неравномерность его **зависит от уровня**. На тихом низ
//! и верх слышны хуже середины; чем тише, тем сильнее. Это кривые равной
//! громкости - те самые, что описаны в ISO 226.
//!
//! Значит одна и та же запись на тихом звучит не «так же, но тише», а **глуше
//! по краям**. Поправка возвращает края на место.
//!
//! ⚠️ На этом устройстве это едва ли не самая заметная ступень: слушают здесь
//! на −36…−49 дБ от полной шкалы, то есть глубоко в области, где кривые
//! расходятся сильнее всего.
//!
//! ## Как считается
//!
//! Разница между кривыми равной громкости - это подъём низа и, слабее, верха.
//! Приближаем её **двумя полками**, а не таблицей: полка это одно звено, а
//! точность таблицы здесь всё равно упирается в то, что настоящий уровень
//! звукового давления мы не знаем.
//!
//! ```text
//!     подъём_низа  = НАКЛОН_NIZA · (опорный − нынешний)
//!     подъём_verha = НАКЛОН_VERHA · (опорный − нынешний)
//! ```
//!
//! ⚠️ Наклоны взяты из расхождения кривых ISO 226: между 80 и 40 фонами низ
//! (около 60 Гц) расходится примерно на 14 дБ, верх (около 10 кГц) - примерно
//! на 5. Отсюда 0,35 и 0,12 децибела подъёма на децибел падения уровня.
//!
//! ⚠️ Поправка **только вверх**. Выше опорного уровня она ничего не делает: там
//! пришлось бы срезать края, а это уже не возвращение к задуманному, а порча.
//!
//! ## Откуда берётся нынешний уровень
//!
//! ⚠️ Не угадывается, а **приходит снаружи**: у стока эта ступень называлась
//! `volume_modeler` и знала уровень от системы. У нас его знает служба - она
//! читает поле VOL самих усилителей и отдаёт сюда. Это единственная ступень,
//! которой нужно знать, насколько громко слушают.

use biquad::Type;

use crate::OUTPUTS;
use crate::filter::{self, BUTTERWORTH, Section};

/// Частота нижней полки, Гц.
const BASS: f32 = 200.0;

/// Частота верхней полки, Гц.
const TREBLE: f32 = 6000.0;

/// Децибел подъёма низа на децибел падения уровня.
///
/// ⚠️ Из расхождения кривых равной громкости: между 80 и 40 фонами низ около
/// 60 Гц расходится примерно на 14 дБ, то есть 14/40 ≈ 0,35.
const BASS_SLOPE: f32 = 0.35;

/// То же для верха: около 5 дБ на 40, то есть 0,12.
const TREBLE_SLOPE: f32 = 0.12;

/// Наибольший подъём, дБ. ⚠️ Без предела на очень тихом поправка разнесла бы
/// низ так, что усилителям стало бы нечем его отдавать.
const BOOST_LIMIT: f32 = 12.0;

/// Настройка равногромкости.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoudnessSettings {
    pub enabled: bool,
    /// Сила, 0..1. Единица - полная поправка по кривым.
    pub amount: f32,
    /// Опорный уровень, дБ от полной шкалы: при нём поправка нулевая.
    ///
    /// ⚠️ Это уровень, на котором запись сведена «как задумано». Обычно берут
    /// довольно громкий: тише него слух и начинает терять края.
    pub reference_db: f32,
    /// Нынешний уровень прослушивания, дБ от полной шкалы.
    pub level_db: f32,
}

impl Default for LoudnessSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.0,
            reference_db: -12.0,
            // ⚠️ Пока служба не сказала иного, считаем, что слушают на опорном:
            // то есть поправки нет. Выдумывать уровень нельзя.
            level_db: -12.0,
        }
    }
}

/// Поправка на равную громкость.
pub struct Loudness {
    enabled: bool,
    /// По две полки на канал: нижняя и верхняя.
    shelves: [[Section; 2]; OUTPUTS],
    sample_rate: f32,
    /// Что сейчас выставлено, чтобы не пересчитывать зря.
    boost: (f32, f32),
}

/// Насколько поднять низ и верх при заданных уровнях и силе, дБ.
///
/// ⚠️ Вынесено отдельно и проверяется само по себе: это вся суть ступени, и
/// ошибка здесь не видна ни в каком отклике.
pub fn boost_db(n: &LoudnessSettings) -> (f32, f32) {
    if !n.enabled || !n.amount.is_finite() || n.amount <= 0.0 {
        return (0.0, 0.0);
    }
    if !n.reference_db.is_finite() || !n.level_db.is_finite() {
        return (0.0, 0.0);
    }

    // Насколько тише опорного. Громче опорного - поправки нет.
    let quieter = (n.reference_db - n.level_db).max(0.0);
    let amount = n.amount.clamp(0.0, 1.0);

    (
        (quieter * BASS_SLOPE * amount).min(BOOST_LIMIT),
        (quieter * TREBLE_SLOPE * amount).min(BOOST_LIMIT),
    )
}

impl Loudness {
    pub fn new(n: &LoudnessSettings, sample_rate: f32) -> Self {
        let fd = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };

        let mut r = Self {
            enabled: false,
            shelves: core::array::from_fn(|_| {
                [
                    filter::build(Type::LowShelf(0.0), fd, BASS, BUTTERWORTH),
                    filter::build(Type::HighShelf(0.0), fd, TREBLE, BUTTERWORTH),
                ]
            }),
            sample_rate: fd,
            boost: (0.0, 0.0),
        };
        r.set(n);
        r
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Подъёмы, которые сейчас выставлены. Для испытаний и отчёта.
    pub fn boost(&self) -> (f32, f32) {
        self.boost
    }

    /// Пересчитать полки под новую настройку.
    ///
    /// ⚠️ Коэффициенты заменяются, состояние фильтров сохраняется: уровень
    /// меняется при каждом движении громкости, и щёлкать на этом нельзя.
    pub fn set(&mut self, n: &LoudnessSettings) {
        let new = boost_db(n);
        self.enabled = new.0 > 0.01 || new.1 > 0.01;

        if (new.0 - self.boost.0).abs() < 0.01 && (new.1 - self.boost.1).abs() < 0.01 {
            return;
        }
        self.boost = new;

        for channel in &mut self.shelves {
            filter::replace(
                &mut channel[0],
                filter::coefficients(Type::LowShelf(new.0), self.sample_rate, BASS, BUTTERWORTH),
            );
            filter::replace(
                &mut channel[1],
                filter::coefficients(
                    Type::HighShelf(new.1),
                    self.sample_rate,
                    TREBLE,
                    BUTTERWORTH,
                ),
            );
        }
    }

    /// Обработать четыре канала на месте.
    pub fn process(&mut self, channels: &mut [Vec<f32>; OUTPUTS], samples: usize) {
        if !self.enabled {
            return;
        }
        let n = channels.iter().fold(samples, |a, k| a.min(k.len()));

        for (shelves, channel) in self.shelves.iter_mut().zip(channels.iter_mut()) {
            for polka in shelves.iter_mut() {
                filter::run_block(polka, &mut channel[..n]);
            }
        }
    }
}

#[cfg(test)]
#[path = "loudness.tests.rs"]
mod tests;
