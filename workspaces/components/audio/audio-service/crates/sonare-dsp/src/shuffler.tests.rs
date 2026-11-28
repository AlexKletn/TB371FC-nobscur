use super::*;

const FS: f32 = 48_000.0;

fn enabled() -> Shuffler {
    Shuffler::new(
        &ShufflerSettings {
            enabled: true,
            amount: 1.0,
            ..Default::default()
        },
        FS,
    )
}

/// Действующее значение противофазной пары после ступени: чистая разность.
///
/// ⚠️ ДЕЙСТВУЮЩЕЕ, а не размах. У тона 8 кГц при 48 кГц всего шесть отсчётов
/// на период, пик в отсчёт не попадает, и сравнение размахов двух сдвинутых
/// по фазе синусов гуляет на десяток процентов само по себе. Первым заходом
/// я мерил размах и дважды получил ложный сбой - сперва сравнив с амплитудой
/// сигнала, потом с непрошедшим размахом.
fn side_rms(s: &mut Shuffler, frequency: f32) -> f32 {
    let n = FS as usize / 2;
    let mut left: Vec<f32> = (0..n)
        .map(|k| 0.3 * (2.0 * core::f32::consts::PI * frequency * k as f32 / FS).sin())
        .collect();
    let mut right: Vec<f32> = left.iter().map(|v| -v).collect();
    s.process(&mut left, &mut right);
    // Хвост: полка уже установилась.
    let tail = &left[left.len() - n / 4..];
    (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt()
}

/// То же, но без ступени.
fn reference_rms(frequency: f32) -> f32 {
    let mut nothing = Shuffler::new(
        &ShufflerSettings {
            enabled: false,
            ..Default::default()
        },
        FS,
    );
    side_rms(&mut nothing, frequency)
}

#[test]
fn mono_is_left_untouched() {
    // ⚠️ Главное свойство: у моно записи разности нет, и делать нечего.
    // Тронь мы её - ступень работала бы громкостью, а не шириной.
    let mut s = enabled();
    let signal: Vec<f32> = (0..256)
        .map(|k| 0.4 * (2.0 * core::f32::consts::PI * 200.0 * k as f32 / FS).sin())
        .collect();
    let mut left = signal.clone();
    let mut right = signal.clone();
    s.process(&mut left, &mut right);

    for (i, (a, b)) in left.iter().zip(&signal).enumerate() {
        assert!(
            (a - b).abs() < 1e-6,
            "моно тронуто на отсчёте {i}: {a} против {b}"
        );
    }
    assert_eq!(left, right, "моно перестало быть моно");
}

#[test]
fn low_difference_is_boosted() {
    let mut s = enabled();
    let boosted = side_rms(&mut s, 200.0) / reference_rms(200.0);
    // Полка на 6 дБ - это вдвое; берём с запасом на установление.
    assert!(
        boosted > 1.7,
        "низкая разность поднялась всего в {boosted} раз"
    );
}

#[test]
fn high_difference_is_left_alone() {
    // ⚠️ Стережёт разделение областей: выше угла работает виртуализация, и
    // две ступени не должны спорить за одну полосу.
    let mut s = enabled();
    let untouched = side_rms(&mut s, 8000.0) / reference_rms(8000.0);
    assert!(
        (untouched - 1.0).abs() < 0.01,
        "высокая разность тронута: во {untouched} раз, ждали единицу"
    );
}

#[test]
fn amount_scales_the_boost() {
    let mut full = enabled();
    let mut half = Shuffler::new(
        &ShufflerSettings {
            enabled: true,
            amount: 0.5,
            ..Default::default()
        },
        FS,
    );
    assert!((full.applied_boost_db() - 6.0).abs() < 0.01);
    assert!((half.applied_boost_db() - 3.0).abs() < 0.01);
    assert!(side_rms(&mut full, 200.0) > side_rms(&mut half, 200.0));
}

#[test]
fn disabled_changes_nothing() {
    let mut s = Shuffler::new(&ShufflerSettings::default(), FS);
    let mut left = vec![0.3, -0.7, 0.1, 0.9];
    let mut right = vec![-0.2, 0.5, 0.4, -0.8];
    let before = (left.clone(), right.clone());
    s.process(&mut left, &mut right);
    assert_eq!((left, right), before);
}

#[test]
fn amount_changes_on_the_fly() {
    let mut s = enabled();
    s.set_amount(0.25);
    assert!((s.applied_boost_db() - 1.5).abs() < 0.01);
    s.set_amount(0.0);
    assert!(!s.enabled());
}

#[test]
fn garbage_in_knobs_does_not_crash() {
    let mut s = enabled();
    s.set_amount(f32::NAN);
    let mut left = vec![0.5; 128];
    let mut right = vec![-0.5; 128];
    s.process(&mut left, &mut right);
    assert!(
        left.iter().chain(right.iter()).all(|v| v.is_finite()),
        "вылезло не-число"
    );
}

#[test]
fn bad_sample_rate_does_not_crash() {
    let mut s = Shuffler::new(
        &ShufflerSettings {
            enabled: true,
            amount: 1.0,
            ..Default::default()
        },
        0.0,
    );
    let mut left = vec![0.5; 64];
    let mut right = vec![-0.5; 64];
    s.process(&mut left, &mut right);
    assert!(left.iter().all(|v| v.is_finite()));
}
