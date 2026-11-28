use super::*;
use crate::spectrum::tone;

const FD: f32 = 48_000.0;

/// Задержка для 10° при обычной голове - около 88,8 мкс.
const DELAY_US: f32 = 88.8;

fn enabled(amount: f32) -> Virtualizer {
    Virtualizer::new(
        &VirtualizerSettings {
            enabled: true,
            amount,
            ..Default::default()
        },
        DELAY_US,
        FD,
    )
}

#[test]
fn disabled_changes_nothing() {
    let mut v = Virtualizer::new(&VirtualizerSettings::default(), DELAY_US, FD);
    assert!(!v.enabled());

    let mut l = tone(1000.0, FD, 0.5, 512);
    let mut p = tone(1500.0, FD, 0.5, 512);
    let (before_l, before_p) = (l.clone(), p.clone());
    v.process(&mut l, &mut p);
    assert_eq!(l, before_l);
    assert_eq!(p, before_p);
}

#[test]
fn zero_amount_equals_disabled() {
    let mut v = enabled(0.0);
    assert!(!v.enabled());
    let mut l = tone(1000.0, FD, 0.5, 256);
    let before = l.clone();
    v.process(&mut l, &mut vec![0.0; 256]);
    assert_eq!(l, before);
}

#[test]
fn identical_channels_stay_identical() {
    // ⚠️ Соразмерность: то, что посередине, не должно расползтись вбок.
    let mut v = enabled(0.7);
    let source = tone(1000.0, FD, 0.5, 4096);
    let mut l = source.clone();
    let mut p = source.clone();

    v.process(&mut l, &mut p);

    for (i, (a, b)) in l.iter().zip(&p).enumerate() {
        assert!((a - b).abs() < 1e-6, "отсчёт {i}: {a} против {b}");
    }
}

/// Усиление разностной составляющей на заданной частоте.
fn gain_difference(amount: f32, frequency: f32) -> f32 {
    let mut v = enabled(amount);
    let source = tone(frequency, FD, 0.4, 16_384);
    let mut l = source.clone();
    let mut p: Vec<f32> = source.iter().map(|x| -x).collect();
    v.process(&mut l, &mut p);

    let n = l.len();
    let raznost: Vec<f32> = l[n / 2..]
        .iter()
        .zip(&p[n / 2..])
        .map(|(a, b)| (a - b) * 0.5)
        .collect();
    crate::spectrum::magnitude_at(&raznost, FD, frequency) / 0.4
}

#[test]
fn the_response_is_a_comb_not_a_flat_boost() {
    // ⚠️ Гребёнка - не изъян, а подпись способа. Петля с задержкой поднимает
    // разностную составляющую там, где обратная связь приходит в такт, и
    // опускает там, где в противофазе. Ровным подъёмом это быть не может.
    //
    // Мерено при силе 0,7 и угле 10°:
    //     400 Гц x1,34   800 Гц x3,07   2000 Гц x0,85   3000 Гц x0,63
    let peak = gain_difference(0.7, 800.0);
    let dropout = gain_difference(0.7, 3000.0);

    assert!(peak > 2.0, "на 800 Гц {peak}, ждали подъём");
    assert!(dropout < 1.0, "на 3000 Гц {dropout}, ждали провал");
    assert!(
        peak > dropout * 3.0,
        "гребёнки нет: {peak} против {dropout}"
    );
}

#[test]
fn peak_height_follows_the_loop_strength() {
    // ⚠️ Стережёт саму суть: усиление петли `1/(1 - сила)`. Разойдётся -
    // значит обратная связь берётся не оттуда или не с тем знаком.
    for amount in [0.4f32, 0.6, 0.7] {
        let expected = 1.0 / (1.0 - amount);
        let peak = gain_difference(amount, 800.0);
        // Полосовые звенья немного срезают - потому допуск щедрый.
        assert!(
            peak > expected * 0.7 && peak < expected * 1.15,
            "сила {amount}: пик {peak}, из формулы {expected}"
        );
    }
}

#[test]
fn the_loop_decays() {
    // ⚠️ Главная опасность рекурсивного подавления: незатухающая петля, то
    // есть вой. Толкаем один отсчёт и смотрим, что всё стихает.
    let mut v = enabled(AMOUNT_LIMIT);
    let mut l = vec![0.0f32; 48_000];
    let mut p = vec![0.0f32; 48_000];
    l[0] = 1.0;

    v.process(&mut l, &mut p);

    let tail = l[24_000..]
        .iter()
        .chain(&p[24_000..])
        .fold(0.0f32, |a, x| a.max(x.abs()));
    assert!(tail < 1e-3, "через полсекунды ещё звенит: {tail}");
    assert!(l.iter().all(|x| x.is_finite()), "петля дала не-число");
}

#[test]
fn bass_is_left_alone() {
    // Ниже нижней границы подавлять нечего - и не должно.
    let mut v = enabled(0.7);
    let source = tone(60.0, FD, 0.4, 16_384);
    let mut l = source.clone();
    let mut p: Vec<f32> = source.iter().map(|x| -x).collect();

    v.process(&mut l, &mut p);

    let settled = 8192;
    let deviation = l[settled..]
        .iter()
        .zip(&source[settled..])
        .fold(0.0f32, |a, (x, y)| a.max((x - y).abs()));
    assert!(deviation < 0.05, "низ изменился на {deviation}");
}

#[test]
fn amount_changes_on_the_fly() {
    let mut v = enabled(0.5);
    v.set_amount(0.0);
    assert!(!v.enabled());
    v.set_amount(0.6);
    assert!(v.enabled());
    // Сверх предела не пускаем: там петля перестаёт затухать.
    v.set_amount(5.0);
    let mut l = vec![0.0f32; 4800];
    l[0] = 1.0;
    let mut p = vec![0.0f32; 4800];
    v.process(&mut l, &mut p);
    assert!(l.iter().all(|x| x.is_finite()));
}

#[test]
fn empty_and_ragged_frames_do_not_crash() {
    let mut v = enabled(0.5);
    v.process(&mut [], &mut []);
    v.process(&mut [0.1; 8], &mut [0.1; 3]);
}
