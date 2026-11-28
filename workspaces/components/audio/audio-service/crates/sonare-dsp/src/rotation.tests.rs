use super::*;

/// Применить перестановку `b` после `a`.
fn format(a: [usize; 4], b: [usize; 4]) -> [usize; 4] {
    [b[a[0]], b[a[1]], b[a[2]], b[a[3]]]
}

#[test]
fn every_permutation_is_a_real_one() {
    for p in Rotation::ALL {
        let mut seen = [false; 4];
        for &i in &p.permutation() {
            assert!(!seen[i], "{p:?}: позиция {i} занята дважды");
            seen[i] = true;
        }
    }
}

#[test]
fn two_clockwise_turns_make_upside_down() {
    let by = Rotation::Clockwise.permutation();
    assert_eq!(format(by, by), Rotation::UpsideDown.permutation());
}

#[test]
fn clockwise_then_back_is_the_identity() {
    let by = Rotation::Clockwise.permutation();
    let counter = Rotation::CounterClockwise.permutation();
    assert_eq!(format(by, counter), Rotation::Straight.permutation());
    assert_eq!(format(counter, by), Rotation::Straight.permutation());
}

#[test]
fn upside_down_is_its_own_inverse() {
    let v = Rotation::UpsideDown.permutation();
    assert_eq!(format(v, v), Rotation::Straight.permutation());
}

#[test]
fn four_clockwise_turns_return_to_the_start() {
    let by = Rotation::Clockwise.permutation();
    let mut p = Rotation::Straight.permutation();
    for _ in 0..4 {
        p = format(p, by);
    }
    assert_eq!(p, Rotation::Straight.permutation());
}

#[test]
fn only_two_rotations_are_sideways() {
    assert!(!Rotation::Straight.sideways());
    assert!(Rotation::Clockwise.sideways());
    assert!(Rotation::CounterClockwise.sideways());
    assert!(!Rotation::UpsideDown.sideways());
}

#[test]
fn control_input_parsing() {
    assert_eq!(Rotation::from_number(0), Rotation::Straight);
    assert_eq!(Rotation::from_number(3), Rotation::UpsideDown);
    // Мусор на управляющем входе не должен ронять обработку.
    assert_eq!(Rotation::from_number(-7), Rotation::Straight);
    assert_eq!(Rotation::from_number(99), Rotation::Straight);
}
