//! Виртуализация: подавление перекрёстных путей.
//!
//! Та самая ступень, ради которой всё и затевалось. Прежде на её месте стояло
//! простое раздвигание мид-сайд - оно честно расширяло образ, но виртуализацией
//! не было: никакой модели направления в нём нет.
//!
//! ## В чём задача
//!
//! У наушников каждое ухо слышит своё. У динамиков - оба:
//!
//! ```text
//!     левый ──────────────► левое ухо      прямой путь
//!          ╲
//!           ╲─────────────► правое ухо     ПЕРЕКРЁСТНЫЙ путь
//! ```
//!
//! Перекрёстный путь и мешает: он приходит позже и глуше, но приходит, и потому
//! образ схлопывается к самим излучателям. Виртуализация - это вычесть его
//! заранее, чтобы до дальнего уха он не дошёл.
//!
//! ## Способ
//!
//! **RACE** - Recursive Ambiophonic Crosstalk Elimination, Glasgal и Miller,
//! 2006. Опубликован открыто и свободно.
//!
//! ```text
//!     левый_выход  = левый_вход  - сила · полоса(задержка(правый_выход))
//!     правый_выход = правый_вход - сила · полоса(задержка(левый_выход))
//! ```
//!
//! ⚠️ Обратная связь берётся из **выхода**, а не из входа - в этом и есть
//! «рекурсивность»: вычтенное само себя доподавляет, и подавление получается
//! глубже, чем от однократного вычитания.
//!
//! ## Почему он здесь уместен, а не притянут
//!
//! Подавление перекрёстных путей работает, лишь когда динамики разнесены
//! **узко** - не более чем на 24°, а образцовый случай - «стереодиполь» ±10°.
//! Годится ли размещение - считает `geometry`, и оно же выводит задержку.
//!
//! ## Почему полоса ограничена
//!
//! ⚠️ **Снизу** - иначе разносит низ. У близко стоящих излучателей на низких
//! частотах разница путей ничтожна, и чтобы что-то подавить, нужно усиление,
//! растущее без предела. Ниже примерно 300 Гц слух направление и так не
//! определяет, а гудеть будет.
//!
//! ⚠️ **Сверху** - потому что выше примерно 8 кГц голова разделяет уши сама,
//! и подавлять уже нечего; зато окраска от задержки там самая слышная.

use biquad::Type;

use crate::delay::DelayLine;
use crate::filter::{self, BUTTERWORTH, Section};

/// Предел силы. Единица и выше - незатухающая петля, то есть вой.
const AMOUNT_LIMIT: f32 = 0.95;

/// Настройка виртуализации.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualizerSettings {
    pub enabled: bool,
    /// Сила подавления: ослабление в петле обратной связи, 0..1.
    ///
    /// Больше - глубже подавление и шире образ, но и заметнее окраска. В
    /// описаниях способа обычно называют 0,5…0,7.
    pub amount: f32,
    /// Нижняя граница действия, Гц.
    pub bass: f32,
    /// Верхняя граница действия, Гц.
    pub treble: f32,
}

impl Default for VirtualizerSettings {
    fn default() -> Self {
        Self {
            // ⚠️ Выключено: слушать и решать, а не включать вслепую.
            enabled: false,
            amount: 0.5,
            bass: 300.0,
            treble: 8000.0,
        }
    }
}

/// Виртуализатор для одной пары каналов.
pub struct Virtualizer {
    enabled: bool,
    amount: f32,
    /// Задержка перекрёстного пути, отсчётов.
    delay: f32,
    /// По линии на канал. Хранит то, что УЖЕ отдано наружу.
    line: [DelayLine; 2],
    /// Полоса действия: по два звена (ВЧ и НЧ) на каждую ветвь обратной связи.
    band: [[Section; 2]; 2],
}

impl Virtualizer {
    /// Завести виртуализатор.
    ///
    /// ⚠️ Задержка приходит **готовой**, а не выводится здесь: она следует из
    /// размещения динамиков и слушателя, и место этому - `geometry`. Иначе
    /// геометрия расползлась бы по ступеням.
    pub fn new(n: &VirtualizerSettings, delay_us: f32, sample_rate: f32) -> Self {
        let fd = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };

        let delay = if delay_us.is_finite() { delay_us } else { 0.0 } * 1e-6 * fd;
        // Запас на самые широкие углы: 180° дают около 800 мкс.
        let limit = (0.001 * fd).ceil() as usize;

        Self {
            enabled: n.enabled && n.amount > 0.0,
            amount: n.amount.clamp(0.0, AMOUNT_LIMIT),
            delay,
            line: [DelayLine::new(limit), DelayLine::new(limit)],
            band: core::array::from_fn(|_| {
                [
                    filter::build(Type::HighPass, fd, n.bass, BUTTERWORTH),
                    filter::build(Type::LowPass, fd, n.treble, BUTTERWORTH),
                ]
            }),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Задержка перекрёстного пути, отсчётов. Для испытаний и проверок.
    pub fn delay_samples(&self) -> f32 {
        self.delay
    }

    /// Сменить силу на ходу. Ноль равносилен выключению.
    ///
    /// ⚠️ Границы полосы и угол ручками не задаются, поэтому пересобирать
    /// фильтры не нужно - и память в звуковом потоке не отводится.
    pub fn set_amount(&mut self, amount: f32) {
        if amount.is_finite() {
            self.amount = amount.clamp(0.0, AMOUNT_LIMIT);
            self.enabled = self.amount > 0.0;
        }
    }

    /// Обработать пару каналов на месте.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.enabled {
            return;
        }

        let n = left.len().min(right.len());
        for i in 0..n {
            // ⚠️ Берём из линий ДО того, как положим новое: иначе получилась бы
            // задержка на отсчёт меньше заданной.
            let from_right = self.line[1].take(self.delay);
            let from_left = self.line[0].take(self.delay);

            let from_right = through_band(&mut self.band[0], from_right);
            let from_left = through_band(&mut self.band[1], from_left);

            let output_left = left[i] - self.amount * from_right;
            let output_right = right[i] - self.amount * from_left;

            // ⚠️ В линии кладём ВЫХОД, а не вход. Это и делает подавление
            // рекурсивным: вычтенное на следующем обороте доподавляется.
            self.line[0].wake(output_left);
            self.line[1].wake(output_right);

            left[i] = output_left;
            right[i] = output_right;
        }
    }
}

fn through_band(biquads: &mut [Section; 2], sample: f32) -> f32 {
    let mut x = sample;
    for z in biquads.iter_mut() {
        x = filter::run(z, x);
    }
    x
}

#[cfg(test)]
#[path = "virtualizer.tests.rs"]
mod tests;
