//! Подъём низа, отступающий при громком.
//!
//! У стока это `bass_enhancer` — четыре величины:
//!
//! ```text
//!     bass-enhancer-enable            = false   ⚠️ во всех 24 случаях
//!     bass-enhancer-boost             = 192     (динамики) / 96 (наушники)
//!     bass-enhancer-cutoff-frequency  = 200 Гц  (динамики) / 160 (наушники)
//!     bass-enhancer-width             = 16
//! ```
//!
//! ⚠️ **Сток не включал его нигде** — ни на одном из восьми профилей, ни на одном
//! из трёх выходов. Это не забывчивость: постоянный подъём низа на таких
//! излучателях — это ход подвижной системы, которого у них нет, и искажения
//! вместо низа.
//!
//! ## Чем это отличается от полосы выравнивания
//!
//! Ничем — если подъём постоянный. Тогда ручка «Полоса 234 Гц» делает ровно то
//! же, и заводить ступень незачем.
//!
//! Смысл появляется, когда подъём **отступает при громком**:
//!
//! ```text
//!     тихо  -> поднимаем полностью: запас есть, динамик справится
//!     громко -> убираем подъём: иначе он уйдёт в искажения
//! ```
//!
//! То есть это подъём **с оглядкой на запас**, а не просто усиление. На тихом
//! слушании (а на этом устройстве слушают на −36…−49 дБ) он даёт весь свой
//! эффект, а на громком молча уходит с дороги.
//!
//! ## Как считается
//!
//! Обратной связи нет, и это нарочно: мы **предсказываем** уровень после
//! подъёма, а не меряем его. Подъём выбираем сами, значит после него уровень
//! будет `уровень_до + подъём` — отсюда прямое условие, без петли, которая
//! могла бы зазвенеть.
//!
//! ```text
//!     доступно = запас − уровень_низа_на_входе
//!     подъём   = min(предел · сила, доступно)
//! ```
//!
//! ⚠️ Убираем подъём **быстро**, возвращаем **медленно**. Это защита: опоздать с
//! уменьшением значит выпустить искажения, опоздать с возвратом — ничего не
//! значит.
//!
//! ## Почему горб, а не полка
//!
//! ⚠️ Полка подняла бы и то, что ниже частоты среза, — а там динамик не играет
//! вовсе. Подъём ушёл бы целиком в ход подвижной системы: искажения есть, звука
//! нет. Горб поднимает там, где отдача ещё осталась.
//!
//! То, что у стока вообще есть величина `width`, это и подтверждает: полке
//! ширина не нужна.

use biquad::Type;

use crate::INPUTS;
use crate::filter::{self, BUTTERWORTH, Section};

/// Как часто пересчитывать подъём, отсчётов при 48 кГц (около 10 мс).
const RECOMPUTE_STEP: usize = 480;

/// Ниже этого уровня считаем, что низа нет вовсе, дБ.
const THRESHOLD_DB: f32 = -70.0;

/// Сколько звеньев на каждом срезе измерителя.
///
/// ⚠️ ДВА, то есть четвёртый порядок. С одним тон 6 кГц просачивался в «полосу
/// низа» на -47 дБ, ступень считала это низом и давала полный подъём там, где
/// низа нет вовсе. Ровно та же болезнь, что была у измерителя спектра в сведении
/// к цели: измеритель мерил свою утечку.
const CUTOFF_STAGES: usize = 2;

/// Настройка подъёма низа.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassBoostSettings {
    pub enabled: bool,
    /// Сила, 0..1.
    pub amount: f32,
    /// Где поднимать, Гц. У стока для динамиков — 200.
    pub frequency: f32,
    /// Ширина горба, октав.
    ///
    /// ⚠️ У стока это `width = 16` в неизвестных единицах. Октава — наша
    /// величина: она хотя бы означает что-то проверяемое.
    pub width_octaves: f32,
    /// Подъём при полной силе и полном запасе, дБ.
    pub limit_db: f32,
    /// Уровень низа, выше которого подъём не даётся вовсе, дБ от полной шкалы.
    ///
    /// ⚠️ Это и есть «запас». Ниже него подъём разрешён, выше — нет.
    pub headroom_db: f32,
}

impl Default for BassBoostSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.0,
            frequency: 200.0,
            width_octaves: 1.0,
            limit_db: 6.0,
            headroom_db: -12.0,
        }
    }
}

/// Подъём низа.
pub struct BassBoost {
    enabled: bool,
    amount: f32,
    frequency: f32,
    q: f32,
    limit_db: f32,
    headroom_db: f32,
    sample_rate: f32,

    /// Измеритель низа: полоса вокруг частоты подъёма, по каждому входу.
    meter: [[Section; CUTOFF_STAGES * 2]; INPUTS],
    /// Огибающая низа - наибольшая из каналов.
    envelope: f32,
    /// Поднимающие звенья, по одному на канал. Усиление у них общее.
    boost: [Section; INPUTS],

    /// Какой подъём сейчас выставлен, дБ.
    applied_db: f32,
    /// Какой подъём запечён в коэффициентах звеньев, дБ.
    ///
    /// ⚠️ Величина ОТДЕЛЬНАЯ от `applied_db`, и это не мелочь. Сперва я
    /// обошёлся одной: «если изменение меньше порога - выходим, не пересобирая».
    /// Но выход происходил ДО сохранения нового значения, и подъём замирал, не
    /// дойдя до цели порога-делённого-на-скорость - на 0,8 дБ.
    recomputed_db: f32,
    samples_to_recompute: usize,
    attack_peak: f32,
    release_peak: f32,
    reduce: f32,
    restore: f32,
}

impl BassBoost {
    pub fn new(n: &BassBoostSettings, sample_rate: f32) -> Self {
        let fd = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let q = q_from_width(n.width_octaves);

        Self {
            enabled: n.enabled && n.amount > 0.0,
            amount: n.amount.clamp(0.0, 1.0),
            frequency: n.frequency,
            q,
            limit_db: n.limit_db.abs(),
            headroom_db: n.headroom_db,
            sample_rate: fd,

            // ⚠️ Мерим ту же полосу, которую и поднимаем: если мерить весь низ, а
            // поднимать горб, запас считался бы не от того.
            meter: core::array::from_fn(|_| {
                core::array::from_fn(|i| {
                    if i < CUTOFF_STAGES {
                        filter::build(Type::HighPass, fd, n.frequency * 0.5, BUTTERWORTH)
                    } else {
                        filter::build(Type::LowPass, fd, n.frequency * 2.0, BUTTERWORTH)
                    }
                })
            }),
            envelope: 0.0,
            boost: core::array::from_fn(|_| {
                filter::build(Type::PeakingEQ(0.0), fd, n.frequency, q)
            }),

            applied_db: 0.0,
            recomputed_db: 0.0,
            samples_to_recompute: RECOMPUTE_STEP,
            // ⚠️ Огибающая ПИКОВАЯ, а не усредняющая: запас - про пики. Усредняющая
            // занижала уровень синуса на 3,9 дБ (среднее |sin| против единицы), и
            // ступень ровно на столько запас и пробивала.
            attack_peak: constant(0.001, fd),
            release_peak: constant(0.150, fd),
            // ⚠️ Убираем быстро, возвращаем медленно. Опоздать с уменьшением -
            // выпустить искажения; опоздать с возвратом - ничего не значит.
            reduce: constant(0.020, fd / RECOMPUTE_STEP as f32),
            restore: constant(0.400, fd / RECOMPUTE_STEP as f32),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Какой подъём сейчас выставлен, дБ. Для испытаний и показа.
    pub fn applied_boost_db(&self) -> f32 {
        self.applied_db
    }

    /// Уровень низа, который видит измеритель, дБ. Для испытаний и показа.
    pub fn bass_level_db(&self) -> f32 {
        in_decibels(self.envelope)
    }

    /// Сменить силу на ходу. Без пересборки звеньев.
    pub fn set_amount(&mut self, amount: f32) {
        if amount.is_finite() {
            self.amount = amount.clamp(0.0, 1.0);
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
            // ⚠️ Меряем по НАИБОЛЬШЕМУ из каналов, а не по сумме и не по
            // середине: запас нужен тому каналу, которому тяжелее. Низ обычно
            // моно, но «обычно» - не то слово, на котором строят защиту.
            let mut v_band = 0.0f32;
            for (channel, biquads) in [&left[i], &right[i]].into_iter().zip(&mut self.meter) {
                let mut z = *channel;
                for section in biquads.iter_mut() {
                    z = filter::run(section, z);
                }
                v_band = v_band.max(z.abs());
            }
            let rate = if v_band > self.envelope {
                self.attack_peak
            } else {
                self.release_peak
            };
            self.envelope += (v_band - self.envelope) * rate;

            self.samples_to_recompute -= 1;
            if self.samples_to_recompute == 0 {
                self.samples_to_recompute = RECOMPUTE_STEP;
                self.recompute();
            }

            left[i] = filter::run(&mut self.boost[0], left[i]);
            right[i] = filter::run(&mut self.boost[1], right[i]);
        }
    }

    /// Пересчитать подъём по нынешнему запасу.
    fn recompute(&mut self) {
        let level_db = in_decibels(self.envelope);

        // ⚠️ Без низа подъём не даём вовсе. Не потому, что он опасен, а потому,
        // что поднимать нечего: горб на пустой полосе - это усиление шума.
        let wanted = if level_db < THRESHOLD_DB {
            0.0
        } else {
            // Сколько можно поднять, не перейдя запас.
            let dostupno = (self.headroom_db - level_db).max(0.0);
            (self.limit_db * self.amount).min(dostupno)
        };

        let rate = if wanted < self.applied_db {
            self.reduce
        } else {
            self.restore
        };
        // ⚠️ Значение сохраняем ВСЕГДА, пересобираем звенья - нет. Иначе подъём
        // замирает, не дойдя до цели: шаг делается меньше порога раньше, чем
        // цель достигнута.
        self.applied_db += (wanted - self.applied_db) * rate;

        // Пересчёт коэффициентов зовут сто раз в секунду, и там синусы и корни.
        if (self.applied_db - self.recomputed_db).abs() < 0.02 {
            return;
        }
        self.recomputed_db = self.applied_db;

        let coeffs = filter::coefficients(
            Type::PeakingEQ(self.recomputed_db),
            self.sample_rate,
            self.frequency,
            self.q,
        );
        for z in self.boost.iter_mut() {
            filter::replace(z, coeffs);
        }
    }
}

/// Добротность горба по его ширине в октавах.
///
/// ⚠️ Отношение известное: `Q = sqrt(2^ш) / (2^ш − 1)`. Для одной октавы выходит
/// 1,41, для двух - 0,67.
fn q_from_width(octaves: f32) -> f32 {
    if !octaves.is_finite() || octaves <= 0.0 {
        return BUTTERWORTH;
    }
    let two = octaves.exp2();
    let denominator = two - 1.0;
    if denominator <= 1e-6 {
        return BUTTERWORTH;
    }
    (two.sqrt() / denominator).clamp(0.1, 10.0)
}

fn in_decibels(value: f32) -> f32 {
    20.0 * value.max(1e-9).log10()
}

/// Скорость сглаживания по постоянной времени в секундах.
fn constant(seconds: f32, frequency: f32) -> f32 {
    if seconds <= 0.0 || frequency <= 0.0 {
        return 1.0;
    }
    1.0 - (-1.0 / (seconds * frequency)).exp()
}

#[cfg(test)]
#[path = "bass_boost.tests.rs"]
mod tests;
