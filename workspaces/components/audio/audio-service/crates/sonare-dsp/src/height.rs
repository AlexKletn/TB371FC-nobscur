//! Высота: подъём образа вверх.
//!
//! ## Почему здесь НЕ годится то, что работает по горизонтали
//!
//! Горизонталь слух определяет прежде всего по **разнице времени** прихода в уши
//! - на неё и опирается подавление перекрёстных путей (см. `virtualizer`).
//!
//! По высоте этой разницы почти нет: уши расположены на одной высоте, и звук
//! сверху и снизу приходит в оба уха одновременно. Подавлять нечего.
//!
//! ## На чём высота держится на самом деле
//!
//! На **спектре**. Ушная раковина окрашивает звук по-разному в зависимости от
//! того, откуда он пришёл, и слух читает эту окраску.
//!
//! Блауэрт назвал это «направленными полосами»: подъём около **8 кГц** слышится
//! как «сверху» - причём независимо от того, где источник на самом деле. Около
//! 1 кГц - как «сзади», около 400 Гц и 4 кГц - как «спереди».
//!
//! ⚠️ Это и есть весь способ: поднять полосу высоты в **верхней** паре и
//! опустить в **нижней**. Никакой модели головы не нужно - нужна одна полоса.
//!
//! ## Второе действие: рассеянное вверх
//!
//! Чего в сигнале нет, того не поднимешь: канала высоты в стерео не бывает. Но
//! есть **рассеянная** составляющая - то, чем левый отличается от правого. Это
//! отражения и послезвучие, то есть ровно то, что в жизни приходит отовсюду, в
//! том числе сверху.
//!
//! ```text
//!     общая      = (Л + П) / 2      прямой звук, локализуется
//!     разностная = (Л − П) / 2      рассеянное, не локализуется
//!
//!     вверх   больше разностной, меньше общей
//!     вниз    больше общей, меньше разностной
//! ```
//!
//! ⚠️ **Сумма пар при этом не меняется.** Что убавили сверху, прибавили снизу -
//! общий уровень остаётся прежним, меняется только распределение. Испытание это
//! стережёт: без такого свойства ручка высоты работала бы ещё и громкостью.
//!
//! ## Почему это уместно именно здесь
//!
//! У устройства четыре излучателя по углам корпуса, то есть настоящая двумерная
//! решётка: верхняя пара **физически выше** нижней. Мы не выдумываем высоту с
//! нуля, а подкрепляем ту, что уже есть.

use biquad::Type;

use crate::OUTPUTS;
use crate::filter::{self, Section};

/// Полоса высоты по Блауэрту, Гц.
const HEIGHT_BAND: f32 = 8000.0;

/// Добротность полосы высоты.
///
/// ⚠️ Широкая нарочно: направленная полоса - это область слуха, а не резонанс.
/// Узкий подъём слышался бы призвуком, а не высотой.
const Q: f32 = 1.0;

/// Настройка высоты.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightSettings {
    pub enabled: bool,
    /// Сила, 0..1.
    pub amount: f32,
    /// Подъём в полосе высоты при силе 1, дБ. Столько же уходит в минус снизу.
    pub boost_db: f32,
    /// Насколько уводить рассеянное вверх при силе 1, 0..1.
    pub diffuse: f32,
}

impl Default for HeightSettings {
    fn default() -> Self {
        Self {
            // ⚠️ Выключено: слушать и решать.
            enabled: false,
            amount: 0.0,
            boost_db: 6.0,
            diffuse: 0.5,
        }
    }
}

/// Подъём образа вверх.
pub struct Height {
    enabled: bool,
    /// Насколько рассеянное уводится вверх, уже с учётом силы.
    diffuse: f32,
    /// Полоса высоты: по звену на канал. Первые два - верхняя пара.
    band: [Section; OUTPUTS],
    sample_rate: f32,
    boost_db: f32,
}

impl Height {
    pub fn new(n: &HeightSettings, sample_rate: f32) -> Self {
        let fd = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };

        let mut v = Self {
            enabled: false,
            diffuse: 0.0,
            band: core::array::from_fn(|_| filter::build(Type::PeakingEQ(0.0), fd, HEIGHT_BAND, Q)),
            sample_rate: fd,
            boost_db: n.boost_db,
        };
        v.set_amount(if n.enabled { n.amount } else { 0.0 }, n.diffuse);
        v
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Сменить силу на ходу.
    ///
    /// ⚠️ Коэффициенты полос пересчитываются, но состояние фильтров сохраняется -
    /// иначе движение ручки щёлкало бы. Памяти не отводится.
    pub fn set_amount(&mut self, amount: f32, diffuse: f32) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ratio = if diffuse.is_finite() {
            diffuse.clamp(0.0, 1.0)
        } else {
            0.0
        };

        self.enabled = amount > 0.0;
        self.diffuse = amount * ratio;

        let boost = self.boost_db * amount;
        for (id, z) in self.band.iter_mut().enumerate() {
            // ⚠️ Верхней паре в плюс, нижней в минус - на том высота и держится.
            let upper = id < OUTPUTS / 2;
            let db = if upper { boost } else { -boost };
            filter::replace(
                z,
                filter::coefficients(Type::PeakingEQ(db), self.sample_rate, HEIGHT_BAND, Q),
            );
        }
    }

    /// Обработать четыре канала на месте.
    ///
    /// Порядок каналов - договорный: 0 и 1 верхняя пара, 2 и 3 нижняя.
    pub fn process(&mut self, channels: &mut [Vec<f32>; OUTPUTS], samples: usize) {
        if !self.enabled {
            return;
        }

        let n = channels.iter().fold(samples, |a, k| a.min(k.len()));

        // Развести рассеянное по высоте. Сумма пар при этом не меняется.
        if self.diffuse > 0.0 {
            let a = self.diffuse;

            let (treble, bass) = channels.split_at_mut(OUTPUTS / 2);
            let (treble_left, treble_right) = treble.split_at_mut(1);
            let (bass_left, bass_right) = bass.split_at_mut(1);

            let quad = treble_left[0][..n]
                .iter_mut()
                .zip(treble_right[0][..n].iter_mut())
                .zip(bass_left[0][..n].iter_mut())
                .zip(bass_right[0][..n].iter_mut());

            for (((vl, vp), nl), np) in quad {
                // ⚠️ Левый и правый берём как СРЕДНЕЕ верхнего и нижнего, а не
                // из одной верхней пары. Сейчас пары несут одно и то же, но это
                // свойство нынешней матрицы разведения, а не закон: задай её
                // иначе - и взятие из одной пары затирало бы содержимое другой.
                let left = (*vl + *nl) * 0.5;
                let right = (*vp + *np) * 0.5;

                let overall = (left + right) * 0.5;
                let difference = (left - right) * 0.5;

                *vl = overall * (1.0 - a) + difference * (1.0 + a);
                *vp = overall * (1.0 - a) - difference * (1.0 + a);
                *nl = overall * (1.0 + a) + difference * (1.0 - a);
                *np = overall * (1.0 + a) - difference * (1.0 - a);
            }
        }

        // Полоса высоты: вверху подъём, внизу провал.
        for (z, channel) in self.band.iter_mut().zip(channels.iter_mut()) {
            filter::run_block(z, &mut channel[..n]);
        }
    }
}

#[cfg(test)]
#[path = "height.tests.rs"]
mod tests;
