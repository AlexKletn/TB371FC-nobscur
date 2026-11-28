//! Одно звено фильтра второго порядка.
//!
//! Тонкая обёртка над крейтом `section`. Своего расчёта коэффициентов не пишем:
//! у него известные подводные камни (устойчивость у краёв полосы, поведение при
//! частоте среза около Найквиста), и крейт живой - см. `implementation/04`.
//!
//! Здесь только два добавления, которых в крейте нет и которые нам нужны:
//!   * ⚠️ **никогда не паниковать**. Обработка идёт в чужом процессе, в потоке
//!     реального времени. Негодные величины должны давать прямой провод, а не
//!     обрыв звука;
//!   * приведение частоты к допустимой: выше половины частоты дискретизации
//!     фильтра не бывает.

use biquad::{Biquad, Coefficients, DirectForm2Transposed, ToHertz, Type};

/// Звено фильтра.
pub type Section = DirectForm2Transposed<f32>;

/// Добротность Баттерворта: самая ровная характеристика в полосе пропускания.
pub const BUTTERWORTH: f32 = core::f32::consts::FRAC_1_SQRT_2;

/// Собрать звено. При негодных величинах даёт прямой провод.
pub fn build(kind: Type<f32>, sample_rate: f32, frequency: f32, q: f32) -> Section {
    Section::new(coefficients(kind, sample_rate, frequency, q))
}

/// Коэффициенты звена. При негодных величинах - коэффициенты прямого провода.
pub fn coefficients(
    kind: Type<f32>,
    sample_rate: f32,
    frequency: f32,
    q: f32,
) -> Coefficients<f32> {
    // ⚠️ Проверка частоты дискретизации - ПЕРВОЙ. Она задаёт границы, в которые
    // приводится всё остальное; при негодной границы выходят вывернутыми.
    if !sample_rate.is_finite() || sample_rate <= 2.0 {
        return wire();
    }

    // ⚠️ Выше Найквиста фильтра не существует, а сток настроен и на 19688 Гц при
    // 48 кГц - это близко к краю. Отступаем, а не отказываемся считать.
    let limit = sample_rate * 0.49;
    let f = if frequency.is_finite() {
        frequency.clamp(1.0, limit)
    } else {
        limit
    };
    let q = if q.is_finite() && q > 0.0 {
        q
    } else {
        BUTTERWORTH
    };

    Coefficients::<f32>::from_params(kind, sample_rate.hz(), f.hz(), q).unwrap_or_else(|_| wire())
}

/// Коэффициенты, пропускающие сигнал без изменений.
pub fn wire() -> Coefficients<f32> {
    Coefficients {
        a1: 0.0,
        a2: 0.0,
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
    }
}

/// Заменить коэффициенты звена, **сохранив его состояние**.
///
/// ⚠️ Именно сохранив: поправки подбирают на слух, и сброс состояния на каждое
/// движение ручки давал бы щелчок в динамике.
pub fn replace(section: &mut Section, coeffs: Coefficients<f32>) {
    section.replace_coefficients(coeffs);
}

/// Прогнать один отсчёт через звено.
///
/// Обёртка нужна, чтобы потребителям не приходилось втягивать к себе признак
/// `Section` ради единственного вызова.
pub fn run(section: &mut Section, sample: f32) -> f32 {
    section.run(sample)
}

/// Прогнать буфер через звено на месте.
pub fn run_block(section: &mut Section, buffer: &mut [f32]) {
    for sample in buffer.iter_mut() {
        *sample = section.run(*sample);
    }
}

/// Усиление звена на заданной частоте, в разах.
///
/// Нужно испытаниям: проверять фильтр по его отклику - единственный способ
/// убедиться, что собрали то, что задумали, а не соседний вид.
pub fn gain_at(biquad_coeffs: &Coefficients<f32>, sample_rate: f32, frequency: f32) -> f32 {
    let w = 2.0 * core::f32::consts::PI * frequency / sample_rate;
    let (s1, c1) = w.sin_cos();
    let (s2, c2) = (2.0 * w).sin_cos();

    let k = biquad_coeffs;
    let numerator_re = k.b0 + k.b1 * c1 + k.b2 * c2;
    let numerator_them = -(k.b1 * s1 + k.b2 * s2);
    let denominator_re = 1.0 + k.a1 * c1 + k.a2 * c2;
    let denominator_them = -(k.a1 * s1 + k.a2 * s2);

    let ch = (numerator_re * numerator_re + numerator_them * numerator_them).sqrt();
    let zn = (denominator_re * denominator_re + denominator_them * denominator_them).sqrt();

    if zn > 0.0 { ch / zn } else { 0.0 }
}

#[cfg(test)]
#[path = "filter.tests.rs"]
mod tests;
