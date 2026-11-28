use super::*;

fn s_steering(steered: bool) -> State {
    let mut s = State::default();
    s.set("Виртуализация", 0.3);
    s.set("Усиление речи", 0.1);
    s.set_steering(steered);
    s
}

fn settings() -> Steering {
    let (v, o) = Steering::parse("video.Усиление речи = 0.8\nvideo.Виртуализация = 0.4\n");
    assert_eq!(o.complaints, Vec::<String>::new());
    v
}

fn take(list: &[(String, f32)], name: &str) -> f32 {
    list.iter()
        .find(|(i, _)| i == name)
        .map(|(_, z)| *z)
        .unwrap()
}

#[test]
fn steering_switched_off_changes_nothing() {
    let (values, steers) = compose_with_steering(
        &s_steering(false),
        &settings(),
        Content::Video,
        Orientation::Undefined,
    );
    assert!(steers.is_empty());
    assert_eq!(take(&values, "Виртуализация"), 0.3);
    assert_eq!(take(&values, "Усиление речи"), 0.1);
}

#[test]
fn steering_substitutes_without_changing_the_desired_state() {
    // ⚠️ Главное свойство всей затеи. Наведение правит то, что уходит в
    // плагин; желаемое человеком остаётся нетронутым.
    let snapshot = s_steering(true);
    let (values, steers) = compose_with_steering(
        &snapshot,
        &settings(),
        Content::Video,
        Orientation::Undefined,
    );

    assert_eq!(take(&values, "Усиление речи"), 0.8);
    assert_eq!(take(&values, "Виртуализация"), 0.4);
    assert_eq!(steers.len(), 2);

    // А в самом состоянии - как было.
    assert_eq!(take(&snapshot.list(), "Усиление речи"), 0.1);
    assert_eq!(take(&snapshot.list(), "Виртуализация"), 0.3);
}

#[test]
fn knobs_outside_the_profile_keep_their_values() {
    let snapshot = {
        let mut s = s_steering(true);
        s.set("Высота", 0.44);
        s
    };
    let (values, _) = compose_with_steering(
        &snapshot,
        &settings(),
        Content::Video,
        Orientation::Undefined,
    );
    assert_eq!(
        take(&values, "Высота"),
        0.44,
        "тронуто то, чего в профиле нет"
    );
}

#[test]
fn unknown_content_is_never_steered() {
    let n = settings();
    for what in [Content::Silence, Content::Unknown] {
        let (values, steers) =
            compose_with_steering(&s_steering(true), &n, what, Orientation::Undefined);
        assert!(steers.is_empty(), "повело на {}", what.name());
        assert_eq!(take(&values, "Усиление речи"), 0.1);
    }
}

#[test]
fn the_held_position_reaches_the_plugin() {
    let (values, _) = compose_with_steering(
        &s_steering(false),
        &settings(),
        Content::Video,
        Orientation::LeftUp,
    );
    assert_eq!(take(&values, orientation::KNOB), 1.0);
}

#[test]
fn a_silent_sensor_does_not_touch_the_rotation_knob() {
    // ⚠️ Главное свойство. Написать ноль при павшем `iio-sensor-proxy` было
    // бы хуже молчания: панорама развернулась бы в «прямо», хотя планшет
    // лежит боком. Ручки не должно быть в списке вовсе.
    let (values, _) = compose_with_steering(
        &s_steering(false),
        &settings(),
        Content::Video,
        Orientation::Undefined,
    );
    assert!(
        !values.iter().any(|(name, _)| name == orientation::KNOB),
        "молчащий датчик всё-таки тронул поворот"
    );
}

#[test]
fn steering_does_not_swallow_the_rotation() {
    // ⚠️ Поворот дописывается ПОСЛЕ наведения. Стережёт порядок: положи мы
    // его раньше, поправка по содержимому могла бы его затереть.
    let (values, steers) = compose_with_steering(
        &s_steering(true),
        &settings(),
        Content::Video,
        Orientation::BottomUp,
    );
    assert!(!steers.is_empty(), "наведение вообще не сработало");
    assert_eq!(take(&values, orientation::KNOB), 3.0);
}
