//! Разнос низа: возврат разности каналов там, где её схлопнула физика.
//!
//! ⚠️ Эта ступень появилась из наблюдения, что **решётки динамиков выходят в
//! торцы** корпуса. Разбор — `implementation/04-processor.md`, раздел 22.1.
//!
//! ## Почему подавление перекрёстных путей внизу невозможно
//!
//! Корпус перестаёт быть акустически малым, когда его полуширина сравнима с
//! длиной волны:
//!
//! ```text
//!     343 м/с / (2 × 0,142 м) ≈ 1200 Гц
//! ```
//!
//! Ниже этого планшет излучает **во все стороны** — до обоих ушей доходит почти
//! одно и то же. Перекрёстный путь равен прямому, и вычитать нечего: разность
//! каналов схлопнута самой физикой, а не записью.
//!
//! Виртуализация (`virtualizer`) там бессильна по построению: она вычитает из
//! канала соседний с задержкой обхода ГОЛОВЫ, а обходить нечего.
//!
//! ## Что можно вместо этого
//!
//! Не вычитать, а **вернуть**: поднять разностную составляющую там, где она
//! потерялась. Приём известен с тридцатых годов — «шаффлер» Блюмлейна, он же
//! возврат низкочастотной разности у близко стоящих излучателей.
//!
//! ```text
//!     Л,П -> середина и разность -> полка на разности внизу -> Л,П
//! ```
//!
//! ⚠️ Середину не трогаем вовсе. Поднимается только то, чем каналы отличаются, —
//! то есть ширина, а не громкость. У моно записи разность нулевая, и ступень
//! честно не делает ничего.
//!
//! ## Чего она НЕ делает
//!
//! ⚠️ Это не замена виртуализации, а её дополнение снизу. Они работают в разных
//! областях и не должны перекрываться:
//!
//! ```text
//!     ниже 1,2 кГц   разнос низа      (вернуть разность)
//!     1,2…3,5 кГц    виртуализация    (вычесть перекрёстный путь)
//!     выше 3,5 кГц   ни то ни другое  (слушатель в тени корпуса)
//! ```
//!
//! ⚠️ Подъём ограничен и невелик. Разность на низах несут те же излучатели,
//! которым низ и так тяжёл; задирать её — верный путь к перегрузке. Потому
//! ступень стоит ДО подъёма низа: тот меряет запас и увидит, что мы добавили.

use biquad::Type;

use crate::filter::{self, Section};

/// Настройка разноса низа.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShufflerSettings {
    pub enabled: bool,
    /// Сила, 0..1.
    pub amount: f32,
    /// Ниже какой частоты поднимать разность, Гц.
    ///
    /// ⚠️ Выводится из ширины корпуса, а не подбирается: `c / (2·полуширина)`.
    /// При 285 мм это около 1200 Гц.
    pub corner_hz: f32,
    /// Насколько поднять разность при полной силе, дБ.
    pub boost_db: f32,
}

impl Default for ShufflerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.0,
            corner_hz: 1200.0,
            boost_db: 6.0,
        }
    }
}

/// Разнос низа.
pub struct Shuffler {
    enabled: bool,
    amount: f32,
    corner_hz: f32,
    boost_db: f32,
    sample_rate: f32,
    /// Полка на разностной составляющей.
    shelf: Section,
    /// Какой подъём запечён в звене, дБ.
    applied_db: f32,
}

impl Shuffler {
    pub fn new(s: &ShufflerSettings, sample_rate: f32) -> Self {
        let fs = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let mut shuffler = Self {
            enabled: s.enabled && s.amount > 0.0,
            amount: s.amount.clamp(0.0, 1.0),
            corner_hz: s.corner_hz,
            boost_db: s.boost_db,
            sample_rate: fs,
            shelf: filter::build(Type::LowShelf(0.0), fs, s.corner_hz, filter::BUTTERWORTH),
            applied_db: f32::NAN,
        };
        shuffler.rebuild();
        shuffler
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Какой подъём разности сейчас выставлен, дБ. Для испытаний и показа.
    pub fn applied_boost_db(&self) -> f32 {
        if self.enabled { self.applied_db } else { 0.0 }
    }

    /// Сменить силу на ходу. Без пересборки, если подъём не уехал.
    pub fn set_amount(&mut self, amount: f32) {
        if !amount.is_finite() {
            return;
        }
        self.amount = amount.clamp(0.0, 1.0);
        self.enabled = self.amount > 0.0;
        self.rebuild();
    }

    fn rebuild(&mut self) {
        // ⚠️ Предел жёсткий и небольшой: разность на низах несут те же
        // излучатели, которым низ и так тяжёл.
        let wanted = (self.boost_db * self.amount).clamp(0.0, 12.0);
        if (wanted - self.applied_db).abs() < 0.01 {
            return;
        }
        self.applied_db = wanted;
        let coeffs = filter::coefficients(
            Type::LowShelf(wanted),
            self.sample_rate,
            self.corner_hz,
            filter::BUTTERWORTH,
        );
        filter::replace(&mut self.shelf, coeffs);
    }

    /// Обработать пару каналов на месте.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.enabled {
            return;
        }
        let n = left.len().min(right.len());

        for i in 0..n {
            let mid = (left[i] + right[i]) * 0.5;
            let side = (left[i] - right[i]) * 0.5;

            // ⚠️ Только разность. Середина проходит нетронутой - иначе это была
            // бы не ширина, а громкость.
            let side = filter::run(&mut self.shelf, side);

            left[i] = mid + side;
            right[i] = mid - side;
        }
    }
}

#[cfg(test)]
#[path = "shuffler.tests.rs"]
mod tests;
