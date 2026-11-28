use super::*;
use crate::spectrum::{self, tone};

const FD: f32 = 48_000.0;

fn settings(level_db: f32) -> LoudnessSettings {
    LoudnessSettings {
        enabled: true,
        amount: 1.0,
        reference_db: -12.0,
        level_db,
    }
}

#[test]
fn no_correction_at_the_reference_level() {
    // ⚠️ Главное свойство: на уровне, для которого запись сведена, ступень
    // не делает ничего. Иначе она портила бы то, что и так верно.
    let (bass, treble) = boost_db(&settings(-12.0));
    assert_eq!(bass, 0.0);
    assert_eq!(treble, 0.0);
}

#[test]
fn no_correction_above_the_reference() {
    // Срезать края на громком - это порча, а не возвращение к задуманному.
    let (bass, treble) = boost_db(&settings(0.0));
    assert_eq!(bass, 0.0);
    assert_eq!(treble, 0.0);
}

#[test]
fn the_quieter_it_is_the_more_boost() {
    let mut previous = (0.0, 0.0);
    for level in [-20.0, -30.0, -40.0, -49.0] {
        let (bass, treble) = boost_db(&settings(level));
        assert!(
            bass > previous.0,
            "на {level} дБ низ {bass} не больше {}",
            previous.0
        );
        assert!(treble > previous.1, "на {level} дБ верх {treble}");
        previous = (bass, treble);
    }
}

#[test]
fn bass_rises_more_than_treble() {
    // ⚠️ Так расходятся кривые равной громкости: низ теряется быстрее.
    let (bass, treble) = boost_db(&settings(-40.0));
    assert!(bass > treble * 2.0, "низ {bass}, верх {treble}");
}

#[test]
fn boost_at_our_level_is_audible_but_not_wild() {
    // При −40 дБ (обычный уровень на этом планшете) должно выйти около
    // 9,8 дБ низа и 3,4 верха - слышно, но не разнос.
    let (bass, treble) = boost_db(&settings(-40.0));
    assert!((bass - 9.8).abs() < 0.3, "низ {bass}");
    assert!((treble - 3.4).abs() < 0.3, "верх {treble}");
}

#[test]
fn the_boost_is_limited() {
    // ⚠️ Без предела на очень тихом низ разнесло бы так, что усилителям
    // стало бы нечем его отдавать.
    let (bass, _) = boost_db(&settings(-120.0));
    assert_eq!(bass, BOOST_LIMIT);
}

#[test]
fn amount_scales_the_boost() {
    let full = boost_db(&settings(-40.0));
    let half = boost_db(&LoudnessSettings {
        amount: 0.5,
        ..settings(-40.0)
    });
    assert!((half.0 - full.0 / 2.0).abs() < 0.01);
}

#[test]
fn disabled_changes_nothing() {
    let mut r = Loudness::new(&LoudnessSettings::default(), FD);
    assert!(!r.enabled());

    let s = tone(1000.0, FD, 0.5, 512);
    let mut k: [Vec<f32>; OUTPUTS] = core::array::from_fn(|_| s.clone());
    let before = k.clone();
    r.process(&mut k, 512);
    assert_eq!(k, before);
}

#[test]
fn bass_and_treble_rise_the_midrange_does_not() {
    let mut r = Loudness::new(&settings(-40.0), FD);
    assert!(r.enabled());

    let measure = |r: &mut Loudness, frequency: f32| {
        let s = tone(frequency, FD, 0.3, 24_000);
        let mut k: [Vec<f32>; OUTPUTS] = core::array::from_fn(|_| s.clone());
        r.process(&mut k, 24_000);
        spectrum::magnitude_at(&k[0][12_000..], FD, frequency) / 0.3
    };

    let at_bass = measure(&mut r, 60.0);
    let v_mid = measure(&mut r, 1000.0);
    let at_upper = measure(&mut r, 12_000.0);

    assert!(at_bass > 2.5, "низ поднялся всего в {at_bass} раз");
    assert!((v_mid - 1.0).abs() < 0.1, "середина изменилась: {v_mid}");
    assert!(at_upper > 1.2, "верх поднялся всего в {at_upper} раз");
}

#[test]
fn bad_values_do_not_crash() {
    for bad in [f32::NAN, f32::INFINITY] {
        assert_eq!(boost_db(&settings(bad)), (0.0, 0.0), "уровень {bad}");
    }
    let mut r = Loudness::new(&settings(f32::NAN), FD);
    let mut k: [Vec<f32>; OUTPUTS] = core::array::from_fn(|_| vec![0.1; 64]);
    r.process(&mut k, 64);
    assert!(k.iter().all(|c| c.iter().all(|x| x.is_finite())));
}
