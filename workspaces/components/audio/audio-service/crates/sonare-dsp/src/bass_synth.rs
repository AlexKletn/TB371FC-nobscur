//! Синтез низа гармониками.
//!
//! Самая ощутимая ступень на этом железе. Излучатели планшетные: ниже примерно
//! 200 Гц у них не остаётся почти ничего, и низ **нельзя усилить - его там
//! физически нет**.
//!
//! Но слух достраивает основу по её гармоникам. Если вместо отсутствующих 60 Гц
//! дать 120, 180 и 240 - ухо услышит 60. Это старое свойство слуха, и на нём
//! держится весь «виртуальный бас».
//!
//! Устройство ступени взято из разбора вендорной библиотеки
//! (`implementation/04-processor.md`): какие полосы, какие гармоники, в каком
//! порядке. Сам расчёт - по учебнику.
//!
//! ```text
//!     вход (два канала)
//!       │
//!     сложить в один: низ ненаправлен, слух его не локализует
//!       │
//!     выделить полосу-основу        из профиля
//!       │
//!     привести к единице по огибающей
//!       │
//!     породить 2-ю, 3-ю, 4-ю гармоники  (многочлены Чебышёва)
//!       │
//!     вернуть размах по огибающей
//!       │
//!     подмешать в полосу              из профиля
//!       │
//!     сложить с исходным, срезав неиграющий низ
//! ```
//!
//! ⚠️ Почему многочлены Чебышёва, а не возведение в степень. Для косинуса
//! `T_n(cos θ) = cos(n θ)` **точно**. Простое `x²` дало бы вторую гармонику вместе
//! с постоянной составляющей и мусором на других частотах; Чебышёв даёт ровно
//! запрошенную гармонику, и её долю можно задавать осмысленно.
//!
//! ⚠️ Почему нужна огибающая. Многочлены точны только для размаха в единицу; на
//! тихом сигнале они дали бы не то. Приводим к единице, считаем, возвращаем размах
//! обратно. Побочная выгода: в тишине огибающая в нуле, а значит постоянные члены
//! `T2` и `T4` не превращаются в щелчок.

use biquad::Type;

use crate::INPUTS;
use crate::filter::{self, BUTTERWORTH, Section};

/// Настройка синтеза низа.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassSynthSettings {
    pub enabled: bool,
    /// Нижняя граница полосы-основы, Гц: откуда берём то, чего не слышно.
    pub base_bass: f32,
    /// Верхняя граница полосы-основы, Гц.
    pub base_treble: f32,
    /// Нижняя граница подмешивания, Гц: где динамик уже играет.
    pub blend_bass: f32,
    /// Верхняя граница подмешивания, Гц.
    pub blend_treble: f32,
    /// Доли 2-й, 3-й и 4-й гармоник, дБ.
    pub harmonics_db: [f32; 3],
    /// Общее усиление подмешиваемого, дБ.
    pub overall_db: f32,
    /// До какой частоты срезать исходный сигнал, Гц.
    pub cutoff_do: f32,
}

impl Default for BassSynthSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            base_bass: 0.0,
            base_treble: 0.0,
            blend_bass: 0.0,
            blend_treble: 0.0,
            // ⚠️ Свои доли, а не чужие: у нас другая цепочка, чужие не подошли бы.
            // Убывающие - так гармонический ряд ведёт себя у настоящих источников.
            harmonics_db: [0.0, -6.0, -12.0],
            overall_db: 0.0,
            cutoff_do: 0.0,
        }
    }
}

/// Порог огибающей, ниже которого считаем, что сигнала нет.
const THRESHOLD: f32 = 1e-5;

/// Синтез низа.
pub struct BassSynth {
    configured: bool,
    enabled: bool,
    /// Выделение полосы-основы: ВЧ на нижней границе, НЧ на верхней.
    allocation: [Section; 2],
    /// Ограничение подмешиваемого той полосой, где динамик играет.
    blend: [Section; 2],
    /// Срез неиграющего низа - по звену на канал.
    cutoff: [Section; INPUTS],
    harmonics: [f32; 3],
    overall: f32,
    envelope: f32,
    boost: f32,
    release: f32,
    /// Рабочий буфер. Заводится один раз, в потоке реального времени не растёт.
    work: Vec<f32>,
}

impl BassSynthSettings {
    fn supports_sample_rate(&self, sample_rate: f32) -> bool {
        let nyquist = sample_rate / 2.0;
        0.0 < self.base_bass
            && self.base_bass < self.base_treble
            && self.base_treble < nyquist
            && 0.0 < self.blend_bass
            && self.blend_bass < self.blend_treble
            && self.blend_treble < nyquist
            && 0.0 < self.cutoff_do
            && self.cutoff_do < nyquist
    }
}

impl BassSynth {
    pub fn new(n: &BassSynthSettings, sample_rate: f32) -> Self {
        let fd = sample_rate;
        let db = |x: f32| 10f32.powf(x / 20.0);

        let configured = n.supports_sample_rate(fd);
        Self {
            configured,
            enabled: n.enabled && configured,
            allocation: [
                filter::build(Type::HighPass, fd, n.base_bass, BUTTERWORTH),
                filter::build(Type::LowPass, fd, n.base_treble, BUTTERWORTH),
            ],
            blend: [
                filter::build(Type::HighPass, fd, n.blend_bass, BUTTERWORTH),
                filter::build(Type::LowPass, fd, n.blend_treble, BUTTERWORTH),
            ],
            cutoff: [
                filter::build(Type::HighPass, fd, n.cutoff_do, BUTTERWORTH),
                filter::build(Type::HighPass, fd, n.cutoff_do, BUTTERWORTH),
            ],
            harmonics: [
                db(n.harmonics_db[0]),
                db(n.harmonics_db[1]),
                db(n.harmonics_db[2]),
            ],
            overall: db(n.overall_db),
            envelope: 0.0,
            boost: constant(0.005, fd),
            release: constant(0.150, fd),
            work: Vec::new(),
        }
    }

    /// Заранее отвести рабочий буфер под кадр не больше `samples`.
    ///
    /// ⚠️ Звать до начала работы. В потоке реального времени отводить память
    /// нельзя: она может отобрать время у обработки и дать провал в звуке.
    pub fn reserve(&mut self, samples: usize) {
        if self.work.len() < samples {
            self.work.resize(samples, 0.0);
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Включить или выключить на ходу.
    ///
    /// ⚠️ Отдельно от пересборки нарочно. Пересобрать ступень значило бы завести
    /// новый рабочий буфер, то есть **отвести память в звуковом потоке** - а это
    /// прямой путь к провалу в звуке. Границы полос ручками не задаются, менять на
    /// ходу надо только это и уровень.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled && self.configured;
    }

    /// Сменить общее усиление подмешиваемого, в разах.
    pub fn set_overall(&mut self, times: f32) {
        if times.is_finite() && times >= 0.0 {
            self.overall = times;
        }
    }

    /// Обработать пару каналов на месте.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.enabled {
            return;
        }

        let n = left.len().min(right.len());
        if n == 0 {
            return;
        }
        self.reserve(n);
        let work = &mut self.work[..n];

        // ⚠️ Складываем каналы в один. Низ ненаправлен - слух его не локализует, а
        // считать одну ветку вместо двух вдвое дешевле. Побочно это убирает биения
        // между гармониками левого и правого.
        for i in 0..n {
            work[i] = (left[i] + right[i]) * 0.5;
        }

        // Полоса-основа: то, чего динамик не сыграет.
        filter::run_block(&mut self.allocation[0], work);
        filter::run_block(&mut self.allocation[1], work);

        for sample in work.iter_mut() {
            let base = *sample;

            // Огибающая: быстро вверх, медленно вниз.
            let span = base.abs();
            let rate = if span > self.envelope {
                self.boost
            } else {
                self.release
            };
            self.envelope += (span - self.envelope) * rate;

            if self.envelope < THRESHOLD {
                *sample = 0.0;
                continue;
            }

            let x = (base / self.envelope).clamp(-1.0, 1.0);
            let x2 = x * x;

            // Многочлены Чебышёва: для косинуса дают ровно n-ю гармонику.
            let second = 2.0 * x2 - 1.0;
            let third = 4.0 * x2 * x - 3.0 * x;
            let fourth = 8.0 * x2 * x2 - 8.0 * x2 + 1.0;

            *sample = (second * self.harmonics[0]
                + third * self.harmonics[1]
                + fourth * self.harmonics[2])
                * self.envelope;
        }

        // Ограничиваем подмешиваемое той полосой, где динамик играет. Заодно
        // отсюда уходят постоянные члены T2 и T4.
        filter::run_block(&mut self.blend[0], work);
        filter::run_block(&mut self.blend[1], work);

        // Срезаем в исходном то, чего динамик всё равно не сыграет.
        filter::run_block(&mut self.cutoff[0], left);
        filter::run_block(&mut self.cutoff[1], right);

        for i in 0..n {
            let addition = work[i] * self.overall;
            left[i] += addition;
            right[i] += addition;
        }
    }
}

/// Скорость сглаживания по постоянной времени в секундах.
fn constant(seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 || sample_rate <= 0.0 {
        return 1.0;
    }
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

#[cfg(test)]
#[path = "bass_synth.tests.rs"]
mod tests;
