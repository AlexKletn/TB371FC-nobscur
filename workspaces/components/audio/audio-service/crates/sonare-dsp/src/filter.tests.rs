use super::*;

const FD: f32 = 48_000.0;

fn v_db(times: f32) -> f32 {
    20.0 * times.log10()
}

#[test]
fn wire_passes_through_unchanged() {
    let mut z = Section::new(wire());
    let mut b = [0.3, -0.7, 1.0, 0.0];
    let before = b;
    run_block(&mut z, &mut b);
    assert_eq!(b, before);
}

#[test]
fn lowpass_passes_bass_and_cuts_treble() {
    let k = coefficients(Type::LowPass, FD, 500.0, BUTTERWORTH);
    assert!(v_db(gain_at(&k, FD, 50.0)) > -0.5, "низ должен проходить");
    assert!(
        v_db(gain_at(&k, FD, 5000.0)) < -30.0,
        "верх должен давиться"
    );
}

#[test]
fn minus_three_db_at_the_cutoff() {
    let k = coefficients(Type::LowPass, FD, 500.0, BUTTERWORTH);
    let db = v_db(gain_at(&k, FD, 500.0));
    assert!((db + 3.0).abs() < 0.3, "на срезе {db} дБ, ждали -3");
}

#[test]
fn highpass_mirrors_lowpass() {
    let k = coefficients(Type::HighPass, FD, 500.0, BUTTERWORTH);
    assert!(v_db(gain_at(&k, FD, 50.0)) < -30.0);
    assert!(v_db(gain_at(&k, FD, 5000.0)) > -0.5);
}

#[test]
fn bandpass_peaks_at_its_centre() {
    let k = coefficients(Type::PeakingEQ(6.0), FD, 1000.0, 2.0);
    let db = v_db(gain_at(&k, FD, 1000.0));
    assert!((db - 6.0).abs() < 0.2, "на середине {db} дБ, ждали 6");
    // Вдали от середины полоса не должна ничего трогать.
    assert!(v_db(gain_at(&k, FD, 50.0)).abs() < 0.5);
    assert!(v_db(gain_at(&k, FD, 18000.0)).abs() < 0.5);
}

#[test]
fn zero_gain_is_transparent() {
    let k = coefficients(Type::PeakingEQ(0.0), FD, 1000.0, 2.0);
    for f in [50.0, 1000.0, 10000.0] {
        assert!(
            v_db(gain_at(&k, FD, f)).abs() < 1e-3,
            "на {f} Гц не прозрачно"
        );
    }
}

#[test]
fn frequency_above_nyquist_does_not_crash() {
    // 19688 Гц при 48 кГц - край, но сток именно так и настроен.
    for f in [19_688.0, 24_000.0, 100_000.0, f32::INFINITY] {
        let k = coefficients(Type::PeakingEQ(3.0), FD, f, 2.0);
        assert!(k.b0.is_finite(), "частота {f} дала не-число");
    }
}

#[test]
fn bad_values_give_a_wire_not_a_panic() {
    let k = coefficients(Type::LowPass, 0.0, 500.0, 1.0);
    assert_eq!(k.b0, 1.0);
    assert_eq!(k.a1, 0.0);

    // Добротность в нуле и отрицательная - подменяются, а не роняют.
    for q in [0.0, -1.0, f32::NAN] {
        let k = coefficients(Type::LowPass, FD, 500.0, q);
        assert!(k.b0.is_finite(), "добротность {q} дала не-число");
    }
}
