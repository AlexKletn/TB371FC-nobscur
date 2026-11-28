use super::*;

const FD: f32 = 48_000.0;

fn enabled() -> Speech {
    Speech::new(
        &SpeechSettings {
            enabled: true,
            amount: 1.0,
            ..SpeechSettings::default()
        },
        FD,
    )
}

/// Простой повторяемый шум.
fn noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1103515245).wrapping_add(12345);
    (*state >> 16) as f32 / 32768.0 - 1.0
}

/// Похожее на речь: шум в полосе речи, качаемый слоговой частотой.
fn speech_like(samples: usize) -> Vec<f32> {
    let mut s = 7u32;
    let mut highpass = filter::build(Type::HighPass, FD, 300.0, BUTTERWORTH);
    let mut lowpass = filter::build(Type::LowPass, FD, 3400.0, BUTTERWORTH);
    (0..samples)
        .map(|k| {
            let t = k as f32 / FD;
            // Слоги: 4 Гц, глубоко.
            let sloga = 0.5 + 0.5 * (2.0 * core::f32::consts::PI * 4.0 * t).sin();
            let v = filter::run(&mut lowpass, filter::run(&mut highpass, noise(&mut s)));
            v * sloga * 0.5
        })
        .collect()
}

/// Похожее на музыку: широкополосный выдержанный звук.
fn music_like(samples: usize) -> Vec<f32> {
    let mut s = 99u32;
    (0..samples).map(|_| noise(&mut s) * 0.3).collect()
}

fn run(r: &mut Speech, signal: &[f32]) {
    let mut l = signal.to_vec();
    let mut p = signal.to_vec();
    r.process(&mut l, &mut p);
}

#[test]
fn the_features_separate_the_signals() {
    // ⚠️ Стережёт САМИ ПРИЗНАКИ, а не итог. Уверенность - произведение двух
    // плавных переходов, и по её падению не понять, который признак уехал.
    // Ожидаемое здесь: речь 0,83/0,66, музыка 0,36/0,04, тон 0,99/0,01.
    let mut got = Vec::new();
    for (name, signal) in [
        ("речь", speech_like(FD as usize * 2)),
        ("музыка", music_like(FD as usize * 2)),
        (
            "тон",
            (0..FD as usize * 2)
                .map(|k| 0.4 * (2.0 * core::f32::consts::PI * 1200.0 * k as f32 / FD).sin())
                .collect(),
        ),
    ] {
        let mut r = enabled();
        run(&mut r, &signal);
        let (d, g) = r.features();
        got.push((name, d, g, r.confidence()));
    }

    let named = |name| got.iter().find(|z| z.0 == name).copied().unwrap();

    let (_, d, g, _) = named("речь");
    assert!(
        d > RATIO_YES,
        "у речи доля всего {d:.3}, ждали больше {RATIO_YES}"
    );
    assert!(g > DEPTH_YES, "у речи глубина всего {g:.3}");

    let (_, d, _, _) = named("музыка");
    assert!(d < RATIO_NET, "музыка попала в полосу речи: доля {d:.3}");

    // ⚠️ У тона доля почти единица - и это ВЕРНО: он и правда посреди полосы
    // речи. Спасает только второй признак.
    let (_, d, g, _) = named("тон");
    assert!(d > RATIO_YES, "тон вдруг не в полосе речи: доля {d:.3}");
    assert!(
        g < DEPTH_NET,
        "выдержанный тон вдруг слоговой: глубина {g:.3}"
    );
}

#[test]
fn speech_is_recognised_music_is_not() {
    // ⚠️ Главное испытание ступени. Обнаружитель, который срабатывает на
    // музыке, хуже отсутствующего: он молча красит всё подряд.
    let mut on_speech = enabled();
    run(&mut on_speech, &speech_like(FD as usize * 2));

    let mut at_music = enabled();
    run(&mut at_music, &music_like(FD as usize * 2));

    assert!(
        on_speech.confidence() > 0.5,
        "речь не узналась: уверенность {}",
        on_speech.confidence()
    );
    assert!(
        at_music.confidence() < 0.2,
        "музыка принята за речь: уверенность {}",
        at_music.confidence()
    );
}

#[test]
fn a_sustained_narrowband_tone_is_not_speech() {
    // ⚠️ Стережёт нужду во ВТОРОМ признаке: тон посреди полосы речи даёт долю
    // около единицы, и одной доли хватило бы, чтобы принять его за речь.
    let mut r = enabled();
    let tone: Vec<f32> = (0..FD as usize * 2)
        .map(|k| 0.4 * (2.0 * core::f32::consts::PI * 1200.0 * k as f32 / FD).sin())
        .collect();
    run(&mut r, &tone);

    assert!(
        r.confidence() < 0.2,
        "выдержанный тон принят за речь: уверенность {}",
        r.confidence()
    );
}

#[test]
fn nothing_is_boosted_in_silence() {
    let mut r = enabled();
    run(&mut r, &vec![0.0; FD as usize]);
    assert_eq!(r.confidence(), 0.0);
    assert_eq!(r.applied_boost_db(), 0.0);
}

#[test]
fn amount_sets_the_boost_limit() {
    // ⚠️ Уверенность - это множитель, а не выключатель: половина силы должна
    // дать половину подъёма на том же сигнале.
    let signal = speech_like(FD as usize * 2);

    let mut full = enabled();
    run(&mut full, &signal);

    let mut half = Speech::new(
        &SpeechSettings {
            enabled: true,
            amount: 0.5,
            ..SpeechSettings::default()
        },
        FD,
    );
    run(&mut half, &signal);

    let ratio = half.applied_boost_db() / full.applied_boost_db();
    assert!(
        (ratio - 0.5).abs() < 0.05,
        "половина силы дала {} от полного подъёма",
        ratio
    );
}

#[test]
fn the_mid_is_boosted_the_side_is_not() {
    // ⚠️ Главное свойство: то, что разведено по краям, ступень не трогает.
    // Иначе она осветляла бы всю музыку, а не поднимала диалог.
    let speech = speech_like(FD as usize * 2);

    let mut r = enabled();
    // Сперва накопим уверенность на речи посредине.
    run(&mut r, &speech);
    assert!(
        r.applied_boost_db() > 1.0,
        "подъём не набрался: {}",
        r.applied_boost_db()
    );

    // Теперь тот же сигнал, но целиком в краях: Л = -П.
    let mut l = speech.clone();
    let mut p: Vec<f32> = speech.iter().map(|v| -v).collect();
    let before: f32 = l.iter().map(|v| v * v).sum();
    r.process(&mut l, &mut p);
    let now: f32 = l.iter().map(|v| v * v).sum();

    assert!(
        (now / before - 1.0).abs() < 0.01,
        "края тронуты: было {before}, стало {now}"
    );
}

#[test]
fn ducking_squeezes_the_side_but_never_kills_it() {
    // ⚠️ Даже при полном приглушении края должны остаться: края в ноль - это
    // моно, и получаться оно из ручки приглушения не должно.
    let mut r = Speech::new(
        &SpeechSettings {
            enabled: true,
            amount: 1.0,
            ducking: 1.0,
            ..SpeechSettings::default()
        },
        FD,
    );
    run(&mut r, &speech_like(FD as usize * 2));
    assert!(r.confidence() > 0.5);

    let mut l = vec![1.0f32; 64];
    let mut p = vec![-1.0f32; 64];
    r.process(&mut l, &mut p);
    assert!(l[63].abs() > 0.3, "края убиты насмерть: {}", l[63]);
}

#[test]
fn disabled_changes_nothing() {
    let mut r = Speech::new(&SpeechSettings::default(), FD);
    let mut l = vec![0.3, -0.7, 0.1, 0.9];
    let mut p = vec![-0.2, 0.5, 0.4, -0.8];
    let before = (l.clone(), p.clone());
    r.process(&mut l, &mut p);
    assert_eq!((l, p), before);
}

#[test]
fn garbage_in_knobs_does_not_crash() {
    let mut r = enabled();
    r.set_amount(f32::NAN, f32::INFINITY);
    let mut l = vec![0.5; 128];
    let mut p = vec![-0.5; 128];
    r.process(&mut l, &mut p);
    assert!(
        l.iter().chain(p.iter()).all(|v| v.is_finite()),
        "вылезло не-число"
    );
}

#[test]
fn smoothstep_runs_from_zero_to_one() {
    assert_eq!(smooth(0.0, 0.2, 0.8), 0.0);
    assert_eq!(smooth(1.0, 0.2, 0.8), 1.0);
    assert!((smooth(0.5, 0.2, 0.8) - 0.5).abs() < 1e-6);
    // Порядок порогов перепутан - отдаём ноль, а не бесконечность.
    assert_eq!(smooth(0.5, 0.8, 0.2), 0.0);
}
