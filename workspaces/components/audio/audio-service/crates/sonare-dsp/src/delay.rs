//! Линия задержки с дробным отводом.
//!
//! Нужна виртуализатору: подавление перекрёстных путей держится на задержке,
//! равной разнице хода звука до ближнего и дальнего уха. Разница эта - доли
//! отсчёта, и округлять её до целого нельзя: от неё зависит, на какой частоте
//! подавление works, а на какой начинает красить.
//!
//! ⚠️ Отвод **дробный**, с междоузловой оценкой по прямой. Для задержек в
//! несколько отсчётов этого хватает с запасом: погрешность такой оценки растёт с
//! частотой, а выше 10 кГц подавлять всё равно нечего - там голова и так
//! разделяет уши.

/// Кольцевая линия задержки.
pub struct DelayLine {
    buffer: Vec<f32>,
    /// Куда положим следующий отсчёт.
    slot: usize,
}

impl DelayLine {
    /// Завести под задержку не больше `largest` отсчётов.
    pub fn new(largest: usize) -> Self {
        // ⚠️ Плюс два: один под сам отсчёт, один под междоузловую оценку, которой
        // нужен сосед. Без запаса дробный отвод у самого края читал бы чужое.
        Self {
            buffer: vec![0.0; largest.max(1) + 2],
            slot: 0,
        }
    }

    /// Наибольшая задержка, которую линия выдержит, в отсчётах.
    pub fn limit(&self) -> f32 {
        (self.buffer.len() - 2) as f32
    }

    /// Положить очередной отсчёт.
    pub fn wake(&mut self, sample: f32) {
        self.buffer[self.slot] = if sample.is_finite() { sample } else { 0.0 };
        self.slot = (self.slot + 1) % self.buffer.len();
    }

    /// Взять отсчёт, положенный `samples` назад. Дробное значение допустимо.
    pub fn take(&self, samples: f32) -> f32 {
        if !samples.is_finite() {
            return 0.0;
        }
        let count = samples.clamp(0.0, self.limit());
        let whole = count.floor();
        let ratio = count - whole;
        let whole = whole as usize;

        let n = self.buffer.len();
        // Последний положенный лежит на slot-1; отступаем от него.
        let closer = (self.slot + n - 1 - whole) % n;
        let dalshe = (closer + n - 1) % n;

        self.buffer[closer] * (1.0 - ratio) + self.buffer[dalshe] * ratio
    }

    /// Забыть всё накопленное.
    pub fn sbrosit(&mut self) {
        self.buffer.fill(0.0);
        self.slot = 0;
    }
}

#[cfg(test)]
#[path = "delay.tests.rs"]
mod tests;
