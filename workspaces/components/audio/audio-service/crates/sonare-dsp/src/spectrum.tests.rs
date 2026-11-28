use super::*;

const FD: f32 = 48_000.0;

#[test]
fn a_tone_is_found_at_its_frequency() {
    let s = tone(1000.0, FD, 1.0, 4800);
    let v = magnitude_at(&s, FD, 1000.0);
    assert!((v - 1.0).abs() < 0.05, "величина {v}, ждали ~1");
}

#[test]
fn almost_nothing_at_other_frequencies() {
    let s = tone(1000.0, FD, 1.0, 4800);
    let v = magnitude_at(&s, FD, 5000.0);
    assert!(v < 0.05, "на чужой частоте {v}, ждали около нуля");
}

#[test]
fn the_span_is_visible() {
    for span in [0.1f32, 0.5, 1.0] {
        let s = tone(440.0, FD, span, 4800);
        let v = magnitude_at(&s, FD, 440.0);
        assert!(
            (v - span).abs() < 0.05 * span.max(0.1),
            "размах {span}: {v}"
        );
    }
}

#[test]
fn silence_gives_zero_not_infinity() {
    let v = magnitude_at(&[0.0; 1024], FD, 1000.0);
    assert_eq!(v, 0.0);
    assert!(in_decibels(v).is_finite());
}

#[test]
fn an_empty_buffer_does_not_crash() {
    assert_eq!(magnitude_at(&[], FD, 1000.0), 0.0);
}
