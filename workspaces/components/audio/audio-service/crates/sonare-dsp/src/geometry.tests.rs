use super::*;

fn example_geometry() -> Geometry {
    Geometry {
        horizontal_mm: 282.0,
        vertical_mm: 150.0,
        distance_mm: 500.0,
        head_radius_mm: 87.5,
    }
}

#[test]
fn angle_shrinks_with_distance() {
    let mut previous = 90.0;
    for distance in [300.0, 400.0, 500.0, 700.0, 1000.0] {
        let r = Geometry {
            distance_mm: distance,
            ..example_geometry()
        };
        let u = r.horizontal_angle();
        assert!(
            u < previous,
            "на {distance} мм угол {u} не меньше {previous}"
        );
        previous = u;
    }
}

#[test]
fn a_pair_at_eight_hundred_mm_spans_about_twenty_degrees() {
    // ⚠️ Любопытная проверка: у стока угол задан 10°, и при нашем разносе
    // это соответствует расстоянию около 79 см. Для планшета далековато -
    // повод усомниться, что 10° там померены, а не оставлены по умолчанию.
    let r = Geometry {
        distance_mm: 800.0,
        ..example_geometry()
    };
    let u = r.horizontal_angle();
    assert!((u - 10.0).abs() < 0.3, "вышло {u}°, ждали около 10");
}

#[test]
fn the_pair_spans_a_wider_angle_at_five_hundred_mm() {
    let r = example_geometry(); // 50 см
    let u = r.horizontal_angle();
    assert!(u > 14.0 && u < 17.0, "на 50 см вышло {u}°");
}

#[test]
fn too_close_for_cancellation() {
    // ⚠️ Ближе примерно 30 см пара перестаёт быть «узкой», и способ не
    // работает в принципе. Об этом надо знать, а не гадать.
    let close = Geometry {
        distance_mm: 250.0,
        ..example_geometry()
    };
    assert!(!close.suits_cancellation(), "{}°", close.horizontal_angle());

    let usual = example_geometry();
    assert!(usual.suits_cancellation());
}

#[test]
fn ten_degrees_gives_about_ninety_us() {
    // ⚠️ Стережёт формулу Вудворта: для 10° в описаниях способа называют
    // примерно такую задержку.
    let r = Geometry {
        distance_mm: 800.0,
        ..example_geometry()
    };
    let us = r.crosstalk_delay_us();
    assert!((us - 88.8).abs() < 2.0, "{us} мкс, ждали около 88,8");
}

#[test]
fn delay_grows_with_the_angle() {
    let far = Geometry {
        distance_mm: 900.0,
        ..example_geometry()
    };
    let close = Geometry {
        distance_mm: 400.0,
        ..example_geometry()
    };
    assert!(
        close.crosstalk_delay_us() > far.crosstalk_delay_us(),
        "ближе - шире угол - длиннее обход головы"
    );
}

#[test]
fn a_larger_head_gives_a_longer_delay() {
    let usual = example_geometry();
    let large = Geometry {
        head_radius_mm: 100.0,
        ..example_geometry()
    };
    assert!(large.crosstalk_delay_us() > usual.crosstalk_delay_us());
}

#[test]
fn the_height_angle_is_smaller_than_the_horizontal() {
    // Корпус шире, чем выше, - значит и угол по высоте уже.
    let r = example_geometry();
    assert!(r.height_angle() < r.horizontal_angle());
}

#[test]
fn bad_values_do_not_crash() {
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let r = Geometry {
            distance_mm: bad,
            ..example_geometry()
        };
        assert!(r.horizontal_angle().is_finite(), "расстояние {bad}");
        assert!(r.crosstalk_delay_us().is_finite(), "расстояние {bad}");
        assert!(!r.sane(), "расстояние {bad} должно считаться негодным");
    }
    assert!(example_geometry().sane());
}

#[test]
fn unspecified_geometry_does_not_supply_a_cancellation_delay() {
    let geometry = Geometry::default();
    assert!(!geometry.suits_cancellation());
    assert_eq!(geometry.crosstalk_delay_us(), 0.0);
}
