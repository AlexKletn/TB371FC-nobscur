use super::*;

#[test]
fn parses_sensor_proxy_positions() {
    assert_eq!(parse("normal"), Orientation::Normal);
    assert_eq!(parse("left-up"), Orientation::LeftUp);
    assert_eq!(parse("right-up"), Orientation::RightUp);
    assert_eq!(parse("bottom-up"), Orientation::BottomUp);
    assert_eq!(parse("undefined"), Orientation::Undefined);
    assert_eq!(parse("face-up"), Orientation::Undefined);
}

#[test]
fn numbers_match_the_dsp_rotation() {
    // ⚠️ Стережёт расхождение с `sonare_dsp::Rotation::from_number`: если
    // там переставят порядок, звук уедет в другую сторону молча.
    assert_eq!(Orientation::Normal.number(), Some(0.0));
    assert_eq!(Orientation::LeftUp.number(), Some(1.0));
    assert_eq!(Orientation::RightUp.number(), Some(2.0));
    assert_eq!(Orientation::BottomUp.number(), Some(3.0));
    assert_eq!(Orientation::Undefined.number(), None);
}

#[test]
fn only_new_known_positions_are_forwarded() {
    let mut current = Orientation::default();
    assert_eq!(update(&mut current, Orientation::Undefined), None);
    assert_eq!(
        update(&mut current, Orientation::LeftUp),
        Some(Orientation::LeftUp)
    );
    assert_eq!(update(&mut current, Orientation::Undefined), None);
    assert_eq!(update(&mut current, Orientation::LeftUp), None);
    assert_eq!(current, Orientation::LeftUp);
    assert_eq!(
        update(&mut current, Orientation::Normal),
        Some(Orientation::Normal)
    );
}
