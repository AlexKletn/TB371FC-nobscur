use super::*;

#[test]
fn whole_sample_delay_is_exact() {
    let mut l = DelayLine::new(8);
    for x in [1.0, 2.0, 3.0, 4.0] {
        l.wake(x);
    }
    assert_eq!(l.take(0.0), 4.0, "ноль назад - последний положенный");
    assert_eq!(l.take(1.0), 3.0);
    assert_eq!(l.take(3.0), 1.0);
}

#[test]
fn fractional_delay_interpolates() {
    let mut l = DelayLine::new(8);
    l.wake(0.0);
    l.wake(10.0);
    // Половина пути от 10 к 0.
    assert!(
        (l.take(0.5) - 5.0).abs() < 1e-5,
        "получилось {}",
        l.take(0.5)
    );
}

#[test]
fn empty_line_returns_silence() {
    let l = DelayLine::new(4);
    for d in [0.0, 1.5, 3.0] {
        assert_eq!(l.take(d), 0.0);
    }
}

#[test]
fn delay_beyond_the_limit_does_not_crash() {
    let mut l = DelayLine::new(4);
    l.wake(1.0);
    for d in [100.0, f32::INFINITY, -5.0, f32::NAN] {
        let z = l.take(d);
        assert!(z.is_finite(), "задержка {d} дала не-число");
    }
}

#[test]
fn a_non_number_does_not_poison_the_line() {
    // ⚠️ Стережёт настоящую опасность: линия стоит в ПЕТЛЕ обратной связи,
    // и одно не-число, попав в неё, осталось бы там навсегда.
    let mut l = DelayLine::new(4);
    l.wake(f32::NAN);
    l.wake(1.0);
    assert!(l.take(0.0).is_finite());
    assert!(l.take(1.0).is_finite());
}

#[test]
fn the_ring_wraps_around() {
    let mut l = DelayLine::new(4);
    for i in 0..100 {
        l.wake(i as f32);
    }
    assert_eq!(l.take(0.0), 99.0);
    assert_eq!(l.take(1.0), 98.0);
}

#[test]
fn reset_forgets_everything() {
    let mut l = DelayLine::new(4);
    l.wake(5.0);
    l.sbrosit();
    assert_eq!(l.take(0.0), 0.0);
}
