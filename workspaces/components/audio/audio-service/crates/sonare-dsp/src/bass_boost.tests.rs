use super::*;

const FD: f32 = 48_000.0;

fn enabled() -> BassBoost {
    BassBoost::new(
        &BassBoostSettings {
            enabled: true,
            amount: 1.0,
            ..BassBoostSettings::default()
        },
        FD,
    )
}

/// Тон на частоте подъёма заданной силы.
fn bass(amplitude: f32, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|k| amplitude * (2.0 * core::f32::consts::PI * 200.0 * k as f32 / FD).sin())
        .collect()
}

fn run(p: &mut BassBoost, signal: &[f32]) -> Vec<f32> {
    let mut l = signal.to_vec();
    let mut pr = signal.to_vec();
    p.process(&mut l, &mut pr);
    l
}

#[test]
fn boosts_fully_when_quiet() {
    // −40 дБ: запаса вдоволь, подъём должен дойти до предела.
    let mut p = enabled();
    run(&mut p, &bass(0.01, FD as usize * 2));

    assert!(
        (p.applied_boost_db() - 6.0).abs() < 0.3,
        "на тихом подъём всего {} дБ, ждали 6",
        p.applied_boost_db()
    );
}

#[test]
fn backs_off_when_loud() {
    // ⚠️ Главное свойство ступени. Постоянный подъём делает и полоса
    // выравнивания; смысл здесь только в отступлении.
    let mut p = enabled();
    run(&mut p, &bass(0.9, FD as usize * 2));

    assert!(
        p.applied_boost_db() < 0.5,
        "на громком подъём остался {} дБ",
        p.applied_boost_db()
    );
}

#[test]
fn reduces_faster_than_it_restores() {
    // ⚠️ Это защита, а не удобство: опоздать с уменьшением значит выпустить
    // искажения, опоздать с возвратом - ничего не значит.
    let mut p = enabled();

    // Накопим полный подъём на тихом.
    run(&mut p, &bass(0.01, FD as usize * 2));
    let full = p.applied_boost_db();
    assert!(full > 5.0);

    // Четверть секунды громкого - подъём должен почти уйти.
    run(&mut p, &bass(0.9, FD as usize / 4));
    let after_loud = p.applied_boost_db();

    // Столько же тихого - вернуться он не должен и близко.
    run(&mut p, &bass(0.01, FD as usize / 4));
    let after_quiet = p.applied_boost_db();

    assert!(after_loud < 1.0, "не убрал: {after_loud}");
    assert!(
        after_quiet < full * 0.8,
        "вернул слишком быстро: {after_quiet} из {full}"
    );
}

#[test]
fn headroom_is_never_exceeded() {
    // ⚠️ То, ради чего всё и затевалось: уровень низа на выходе не должен
    // уходить выше запаса больше чем на волосок.
    let n = BassBoostSettings {
        enabled: true,
        amount: 1.0,
        headroom_db: -12.0,
        ..BassBoostSettings::default()
    };

    for amplitude in [0.005f32, 0.02, 0.1, 0.3, 0.8] {
        let mut p = BassBoost::new(&n, FD);
        let output = run(&mut p, &bass(amplitude, FD as usize * 2));

        // Пик на последней десятой доле секунды: подъём уже установился.
        let tail = &output[output.len() - FD as usize / 10..];
        let peak = tail.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let peak_db = in_decibels(peak);
        let before_db = in_decibels(amplitude);

        // Выше запаса подниматься нельзя; ниже - сколько угодно, это вход.
        assert!(
            peak_db <= (-12.0f32).max(before_db) + 1.0,
            "при входе {before_db:.1} дБ вышло {peak_db:.1} дБ - запас пробит"
        );
    }
}

#[test]
fn boosts_nothing_without_bass() {
    // ⚠️ Стережёт усиление шума: горб на пустой полосе поднимал бы только его.
    let mut p = enabled();
    let treble: Vec<f32> = (0..FD as usize)
        .map(|k| 0.3 * (2.0 * core::f32::consts::PI * 6000.0 * k as f32 / FD).sin())
        .collect();
    run(&mut p, &treble);

    assert!(
        p.applied_boost_db() < 0.5,
        "поднял там, где низа нет: {} дБ",
        p.applied_boost_db()
    );
}

#[test]
fn amount_sets_the_limit() {
    let mut full = enabled();
    run(&mut full, &bass(0.01, FD as usize * 2));

    let mut half = BassBoost::new(
        &BassBoostSettings {
            enabled: true,
            amount: 0.5,
            ..BassBoostSettings::default()
        },
        FD,
    );
    run(&mut half, &bass(0.01, FD as usize * 2));

    let ratio = half.applied_boost_db() / full.applied_boost_db();
    assert!((ratio - 0.5).abs() < 0.05, "половина силы дала {ratio}");
}

#[test]
fn disabled_changes_nothing() {
    let mut p = BassBoost::new(&BassBoostSettings::default(), FD);
    let mut l = vec![0.3, -0.7, 0.1, 0.9];
    let mut pr = vec![-0.2, 0.5, 0.4, -0.8];
    let before = (l.clone(), pr.clone());
    p.process(&mut l, &mut pr);
    assert_eq!((l, pr), before);
}

#[test]
fn garbage_in_knobs_does_not_crash() {
    let mut p = enabled();
    p.set_amount(f32::NAN);
    let mut l = vec![0.5; 1024];
    let mut pr = vec![-0.5; 1024];
    p.process(&mut l, &mut pr);
    assert!(
        l.iter().chain(pr.iter()).all(|v| v.is_finite()),
        "вылезло не-число"
    );
}

#[test]
fn q_from_width_matches_textbook() {
    // Октава: Q = sqrt(2)/(2-1) = корень из двух.
    assert!((q_from_width(1.0) - core::f32::consts::SQRT_2).abs() < 0.001);
    assert!((q_from_width(2.0) - 0.6667).abs() < 0.001);
    // Мусор не роняет и не даёт бессмыслицы.
    assert_eq!(q_from_width(0.0), BUTTERWORTH);
    assert_eq!(q_from_width(f32::NAN), BUTTERWORTH);
}
