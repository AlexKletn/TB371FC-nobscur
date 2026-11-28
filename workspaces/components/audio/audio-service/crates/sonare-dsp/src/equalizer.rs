//! Поканальное выравнивание: цепочка полос на один канал.
//!
//! ⚠️ Почему поканально. Все четыре излучателя - **один и тот же**
//! `spinel_230418Speaker_yc.speaker` (`spec/09-content.md`), но стоят в разных
//! местах корпуса, в разных объёмах и с разными отверстиями. Значит различаться
//! должна поправка, а не роль.
//!
//! ⚠️ И обратное: **делить полосы между парами нельзя**. Отдельного низкочастотника
//! нет, все четыре одинаковы.
//!
//! ⚠️ Усиления по умолчанию **в нуле**. Чужие сюда не переносятся (они и под чужую
//! цепочку настраивались), а своих пока нет - их надо померить. До измерений эта
//! ступень честно ничего не делает.

use biquad::Type;

use crate::band::Band;
use crate::filter::{self, Section};

/// Выравнивание одного канала.
///
/// ⚠️ Звенья заводятся **на все** полосы сразу и живут всё время работы, даже
/// когда полоса стоит в нуле. Так сделано ради подстройки на ходу: поправки
/// подбирают на слух, и пересобирать цепь на каждое движение ручки значило бы
/// щёлкать в динамиках. Обновляются одни коэффициенты, состояние фильтра
/// сохраняется.
///
/// ⚠️ Прозрачные полосы при этом всё равно **не считаются** - у каждой есть
/// признак деятельности. Двадцать полос на четыре канала это восемьдесят звеньев,
/// и до измерений ни одно из них не нужно.
pub struct Equalizer {
    biquads: Vec<Section>,
    /// Делает ли полоса хоть что-нибудь. Ровно по звену на признак.
    active: Vec<bool>,
}

impl Equalizer {
    /// Собрать по описанию полос.
    pub fn new(bands: &[Band], sample_rate: f32) -> Self {
        let mut v = Self {
            biquads: bands
                .iter()
                .map(|p| filter::build(kind(p), sample_rate, p.frequency, p.q))
                .collect(),
            active: bands.iter().map(active).collect(),
        };
        v.update(bands, sample_rate);
        v
    }

    /// Пересчитать коэффициенты, не сбрасывая состояние фильтров.
    ///
    /// Полосы сверх заведённых пропускаются: число полос по ходу работы не меняется.
    pub fn update(&mut self, bands: &[Band], sample_rate: f32) {
        for (id, p) in bands.iter().enumerate().take(self.biquads.len()) {
            filter::replace(
                &mut self.biquads[id],
                filter::coefficients(kind(p), sample_rate, p.frequency, p.q),
            );
            self.active[id] = active(p);
        }
    }

    /// Прогнать буфер через деятельные полосы на месте.
    pub fn process(&mut self, buffer: &mut [f32]) {
        for (z, &active) in self.biquads.iter_mut().zip(&self.active) {
            if active {
                filter::run_block(z, buffer);
            }
        }
    }

    /// Сколько полос на самом деле считается.
    pub fn active(&self) -> usize {
        self.active.iter().filter(|d| **d).count()
    }

    /// Сколько полос заведено всего.
    pub fn bands(&self) -> usize {
        self.biquads.len()
    }
}

fn active(p: &Band) -> bool {
    p.gain_db.abs() > 0.01
}

fn kind(p: &Band) -> Type<f32> {
    Type::PeakingEQ(p.gain_db)
}

#[cfg(test)]
#[path = "equalizer.tests.rs"]
mod tests;
