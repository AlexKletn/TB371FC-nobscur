//! Сведение спектра к целевой кривой.
//!
//! У стока это `ieq` - «умный эквалайзер». Отличие от обычного выравнивания
//! существенное:
//!
//! | | обычное выравнивание | сведение к цели |
//! |---|---|---|
//! | что задаётся | **поправка**: подними здесь на 3 дБ | **цель**: пусть здесь будет столько |
//! | от записи | не зависит | зависит: считает, что в ней уже есть |
//!
//! То есть цель - это желаемая **окраска**, а поправка вычисляется на ходу из
//! того, чем запись от неё отличается. У стока этим и различались «Музыка» и
//! «Кино»: одна и та же цепь, разные целевые кривые.
//!
//! ## Как считается
//!
//! ```text
//!     на каждый отсчёт:  общий сигнал -> 20 полосовых -> огибающие
//!     раз в ~30 мс:      измеренная форма -> сравнить с целью -> поправки
//! ```
//!
//! ⚠️ **Обе формы приводятся к своему среднему.** Это главное: сравнивается
//! ФОРМА спектра, а не уровень. Без этого ступень подтягивала бы и общую
//! громкость, то есть работала бы автоуровнем - а его мы не хотим.
//!
//! ⚠️ Поправки движутся **медленно** и ограничены. Быстрое слежение за спектром
//! слышно как «дыхание»: тихие места подтягиваются, громкие оседают.
//!
//! ⚠️ На тишине поправки **замирают**. Спектр тишины - это шум измерителя, и
//! сводить его к цели значило бы гнать фильтры в упор по случайным числам.
//!
//! ## Где стоит
//!
//! До разведения, на паре каналов: измеряем по их сумме, правим обе. После
//! разведения пришлось бы держать вчетверо больше правящих звеньев с тем же
//! итогом - пары несут одно и то же.

use biquad::Type;

use crate::INPUTS;
use crate::band::{Band, GRID};
use crate::filter::{self, Section};

/// Сколько полос. Сетка та же, что у выравнивания.
pub const BANDS: usize = GRID.len();

/// Как часто пересчитывать поправки, отсчётов при 48 кГц (около 30 мс).
const RECOMPUTE_STEP: usize = 1440;

/// Ниже этого уровня поправки замирают: это уже шум, а не музыка.
const SILENCE_THRESHOLD_DB: f32 = -70.0;

/// Насколько полоса может отстать от САМОЙ ГРОМКОЙ, чтобы её ещё правили, дБ.
///
/// ⚠️ Без этого ступень задирала бы ПУСТЫЕ полосы. Их «измеренное» уходит
/// глубоко вниз, разница с целью выходит огромной, и поправка упирается в
/// предел - поднимая один шум измерителя.
///
/// ⚠️ Отсчёт от ГРОМЧАЙШЕЙ, а не от средней. Первым заходом я взял среднюю - и
/// на чистом тоне отсечка не сработала вовсе: девятнадцать пустых полос сами же
/// и утянули среднюю на пол, так что «тише средней на 25 дБ» не оказалось ни
/// одной. Опора должна лежать на том, что в сигнале ЕСТЬ.
///
/// Порог щедрый: у музыки верх бывает и на 40 дБ ниже низа, и это настоящее
/// содержимое, которое цель вправе тянуть. Отсекаем лишь заведомо пустое.
///
/// ⚠️ Ниже 45 дБ опускать нельзя: столько склоны наших же полос дают на чистом
/// тоне через две-три полосы. Опусти порог - и отсечка начнёт срезать соседей
/// настоящего сигнала. Померено, а не прикинуто (см. испытания).
///
/// Пустые полосы плавно возвращаются к нулю, а не замирают: замри они - и
/// случайный всплеск оставил бы поправку навсегда.
const DROPOUT_DB: f32 = 45.0;

/// Сколько звеньев в одной полосе измерителя.
///
/// ⚠️ ТРИ, а не одно. Одиночный полосовой биквад - никудышный измеритель: у него
/// склоны около 9 дБ на октаву, и чистый тон на 1031 Гц он показывает как
/// сорокадецибельный СКАТ через весь спектр - полоса 47 Гц «видит» тон, до
/// которого четыре с половиной октавы. Ступень честно выравнивала бы этот скат,
/// задирая низ в упор по сигналу, которого там нет.
///
/// ⚠️ Поймано испытанием, а увидено - только когда я РАСПЕЧАТАЛ спектр. До того
/// я дважды правил отсечку, считая, что дело в ней: отсечка отсекала верно, врал
/// сам измеритель.
///
/// Шесть порядков - то, что стандарт (ANSI S1.11) требует от третьоктавного
/// анализатора. Шестьдесят звеньев по ОДНОМУ сигналу; на четырёх каналах такого
/// мы бы не потянули, а на общей сумме - потянем.
const METER_STAGES: usize = 3;

/// Во сколько раз сузить каждое звено, чтобы каскад дал нужную ширину.
///
/// ⚠️ Три одинаковых звена подряд сужают полосу: где одно даёт -3 дБ, три дают
/// -9. Чтобы каскад вышел третьоктавным, каждое звено должно быть ШИРЕ, то есть
/// с меньшей добротностью: `sqrt(2^(1/3) - 1)` = 0,51.
const CASCADE_NARROWING: f32 = 0.509_88;

/// Во сколько раз полоса измерителя усиливает то, что попало в её центр.
///
/// ⚠️ Полосовое звено крейта построено в форме «постоянная крутизна склонов»: в
/// центре оно усиливает В ДОБРОТНОСТЬ раз, а не в единицу. У каскада из трёх -
/// в КУБ добротности. Добротность у нас по полосам разная (считается по
/// соседям), и сетка внизу редкая - оттого разброс собственного усиления вышел
/// 57 дБ: от -34,8 на 47 Гц до +21,8 на 5813 Гц.
///
/// ⚠️ Это и был весь «провал низа»: розовый шум, который у постояннодобротного
/// набора обязан читаться ровно, показывал скат в 48 дБ. Врал не сигнал, а
/// линейка. Ловится испытанием `a_band_reads_unity_at_its_own_frequency`.
fn own_gain(q_zvena: f32) -> f32 {
    let q = q_zvena.max(1e-6);
    q.powi(METER_STAGES as i32)
}

/// Насколько поправка приближается к желаемой за один пересчёт.
///
/// ⚠️ Медленно нарочно: при 30 мс на шаг это около полусекунды на установление.
/// Быстрее - и слышно, как обработка «дышит» вслед за музыкой.
const SMOOTHING: f32 = 0.06;

/// Настройка сведения к цели.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IeqSettings {
    pub enabled: bool,
    /// Сила, 0..1. Единица - свести к цели полностью.
    pub amount: f32,
    /// Целевая кривая, децибелы. ⚠️ Это ФОРМА: общий сдвиг ничего не меняет.
    pub target_db: [f32; BANDS],
    /// Насколько сильно позволено править одну полосу, дБ.
    pub limit_db: f32,
}

impl Default for IeqSettings {
    /// Ровная цель: ступень выключена и цель ничего не требует.
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.0,
            target_db: [0.0; BANDS],
            limit_db: 6.0,
        }
    }
}

/// Сведение спектра к цели.
pub struct Ieq {
    enabled: bool,
    amount: f32,
    target_db: [f32; BANDS],
    limit_db: f32,
    /// Полосовые звенья измерителя: работают по общему сигналу.
    meter: [[Section; METER_STAGES]; BANDS],
    /// Чем делить показание полосы, чтобы она читала единицу. См.
    /// `own_gain`.
    meter_correction: [f32; BANDS],
    /// Огибающие по полосам.
    envelope: [f32; BANDS],
    /// Правящие звенья: свой набор на каждый входной канал.
    correction: [[Section; BANDS]; INPUTS],
    /// Что сейчас выставлено, дБ.
    gain_db: [f32; BANDS],
    samples_to_recompute: usize,
    sample_rate: f32,
    boost: f32,
    release: f32,
}

impl Ieq {
    pub fn new(n: &IeqSettings, sample_rate: f32) -> Self {
        let fd = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let grid = Band::even_grid();

        Self {
            enabled: n.enabled && n.amount > 0.0,
            amount: n.amount.clamp(0.0, 1.0),
            target_db: n.target_db,
            limit_db: n.limit_db.abs(),
            meter: core::array::from_fn(|i| {
                core::array::from_fn(|_| {
                    filter::build(
                        Type::BandPass,
                        fd,
                        grid[i].frequency,
                        grid[i].q * CASCADE_NARROWING,
                    )
                })
            }),
            meter_correction: core::array::from_fn(|i| {
                1.0 / own_gain(grid[i].q * CASCADE_NARROWING)
            }),
            envelope: [0.0; BANDS],
            correction: core::array::from_fn(|_| {
                core::array::from_fn(|i| {
                    filter::build(Type::PeakingEQ(0.0), fd, grid[i].frequency, grid[i].q)
                })
            }),
            gain_db: [0.0; BANDS],
            samples_to_recompute: RECOMPUTE_STEP,
            sample_rate: fd,
            // ⚠️ Огибающая измерителя медленная: нам нужна форма спектра
            // музыки, а не её отдельные удары.
            boost: constant(0.050, fd),
            release: constant(0.400, fd),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Что измеритель сейчас видит по полосам, дБ. Для испытаний и показа.
    pub fn measured_db(&self) -> [f32; BANDS] {
        core::array::from_fn(|i| 20.0 * self.envelope[i].max(1e-9).log10())
    }

    /// Поправки, которые сейчас выставлены. Для испытаний и показа.
    pub fn gain_db(&self) -> [f32; BANDS] {
        self.gain_db
    }

    /// Сменить силу и цель на ходу.
    pub fn set(&mut self, amount: f32, target_db: &[f32; BANDS]) {
        if amount.is_finite() {
            self.amount = amount.clamp(0.0, 1.0);
            self.enabled = self.amount > 0.0;
        }
        if target_db.iter().all(|v| v.is_finite()) {
            self.target_db = *target_db;
        }
    }

    /// Обработать пару каналов на месте.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.enabled {
            return;
        }
        let n = left.len().min(right.len());

        for i in 0..n {
            // ⚠️ Измеряем по ОБЩЕМУ сигналу: форма спектра у пары одна, а
            // двадцать полосовых звеньев вместо сорока вдвое дешевле.
            let summed = (left[i] + right[i]) * 0.5;

            for ((kaskad, envelope), correction) in self
                .meter
                .iter_mut()
                .zip(self.envelope.iter_mut())
                .zip(self.meter_correction.iter())
            {
                let mut v_band = summed;
                for z in kaskad.iter_mut() {
                    v_band = filter::run(z, v_band);
                }
                let v_band = v_band.abs() * correction;
                let rate = if v_band > *envelope {
                    self.boost
                } else {
                    self.release
                };
                *envelope += (v_band - *envelope) * rate;
            }

            self.samples_to_recompute -= 1;
            if self.samples_to_recompute == 0 {
                self.samples_to_recompute = RECOMPUTE_STEP;
                self.recompute();
            }
        }

        for (channel, biquads) in [left, right].into_iter().zip(self.correction.iter_mut()) {
            for z in biquads.iter_mut() {
                filter::run_block(z, &mut channel[..n]);
            }
        }
    }

    /// Пересчитать поправки по измеренному спектру.
    fn recompute(&mut self) {
        let measured_db: [f32; BANDS] =
            core::array::from_fn(|i| 20.0 * self.envelope[i].max(1e-9).log10());

        let loudest = measured_db.iter().copied().fold(f32::MIN, f32::max);

        // ⚠️ Тишина: поправки замирают. Спектр тишины - это шум измерителя.
        // ⚠️ По ГРОМЧАЙШЕЙ полосе, а не по средней: средняя на редком сигнале
        // (один тон, чистый низ) лежит на полу, хотя музыка идёт.
        if loudest < SILENCE_THRESHOLD_DB {
            return;
        }

        // Полоса живая, если в ней вообще что-то есть.
        let pol = loudest - DROPOUT_DB;
        let live = |i: usize| measured_db[i] >= pol;

        // ⚠️ Оба средних - по ОДНОМУ И ТОМУ ЖЕ набору полос. Возьми среднее цели
        // по всем двадцати, а измеренного по пяти живым - и сравнивались бы
        // формы, снятые с разных мест: перекос вылез бы как общий сдвиг.
        let measured_mean = mean_by(&measured_db, live);
        let mean_celi = mean_by(&self.target_db, live);

        for (i, gain) in self.gain_db.iter_mut().enumerate() {
            // ⚠️ В пустой полосе править нечего: ведём её обратно к нулю.
            let target = if !live(i) {
                0.0
            } else {
                // ⚠️ Обе формы - относительно своего среднего. Так сравнивается
                // форма, а не уровень: иначе вышел бы автоуровень.
                let wanted = (self.target_db[i] - mean_celi) - (measured_db[i] - measured_mean);
                (wanted * self.amount).clamp(-self.limit_db, self.limit_db)
            };

            *gain += (target - *gain) * SMOOTHING;
        }

        let grid = Band::even_grid();
        for biquads in self.correction.iter_mut() {
            for (i, z) in biquads.iter_mut().enumerate() {
                filter::replace(
                    z,
                    filter::coefficients(
                        Type::PeakingEQ(self.gain_db[i]),
                        self.sample_rate,
                        grid[i].frequency,
                        grid[i].q,
                    ),
                );
            }
        }
    }
}

/// Среднее по отобранным полосам.
///
/// ⚠️ Пустой отбор невозможен - громчайшая полоса всегда проходит - но если он
/// всё же выйдет пустым, вернём ноль, а не бесконечность.
fn mean_by(values: &[f32; BANDS], suits: impl Fn(usize) -> bool) -> f32 {
    let mut sum = 0.0;
    let mut count = 0;
    for (i, z) in values.iter().enumerate() {
        if suits(i) {
            sum += *z;
            count += 1;
        }
    }
    if count == 0 { 0.0 } else { sum / count as f32 }
}

/// Скорость сглаживания по постоянной времени в секундах.
fn constant(seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 || sample_rate <= 0.0 {
        return 1.0;
    }
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

#[cfg(test)]
#[path = "ieq.tests.rs"]
mod tests;
