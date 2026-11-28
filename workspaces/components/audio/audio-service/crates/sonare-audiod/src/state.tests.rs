use super::*;

#[test]
fn the_initial_state_knows_every_knob_of_the_plugin() {
    let s = State::default();
    let knobs = ports::descriptor()
        .ports
        .iter()
        // ⚠️ Производные величины сюда НЕ попадают: их задаёт служба из
        // железа, а не человек. Держи мы их как желаемое - служба
        // затирала бы собственный же расчёт.
        .filter(|p| p.kind == Kind::Control && !ports::DERIVED.contains(&p.name))
        .count();
    assert_eq!(s.list().len(), knobs);
    assert!(s.list().iter().all(|(_, z)| *z == 0.0));
    assert!(!s.bypassed());
}

#[test]
fn a_known_name_is_accepted_an_unknown_one_is_not() {
    let mut s = State::default();
    assert!(s.set("Виртуализация", 0.5));
    assert!(!s.set("Такой ручки нет", 0.5));
}

#[test]
fn a_value_is_clamped_to_the_limits() {
    // ⚠️ Собеседник не обязан соблюдать пределы - служба обязана.
    let mut s = State::default();

    s.set("Виртуализация", 99.0);
    assert_eq!(find(&s, "Виртуализация"), 1.0);

    s.set("Виртуализация", -5.0);
    assert_eq!(find(&s, "Виртуализация"), 0.0);

    s.set("Полоса 47 Гц", 1000.0);
    assert_eq!(find(&s, "Полоса 47 Гц"), ports::BAND_LIMIT);
}

#[test]
fn a_non_number_is_refused() {
    let mut s = State::default();
    assert!(!s.set("Высота", f32::NAN));
    assert!(!s.set("Высота", f32::INFINITY));
    assert_eq!(find(&s, "Высота"), 0.0);
}

#[test]
fn reset_leaves_the_mode_alone() {
    // ⚠️ Обход - это про режим прослушивания, а не про обработку. Сбрасывая
    // ручки, режим менять нельзя: иначе кнопка «сбросить» тихо включала бы
    // обработку обратно.
    let mut s = State::default();
    s.set_bypass(true);
    s.set("Высота", 0.7);

    s.reset();

    assert_eq!(find(&s, "Высота"), 0.0);
    assert!(s.bypassed(), "режим должен остаться");
}

#[test]
fn state_survives_a_format_parse_round_trip() {
    let mut s = State::default();
    s.set_bypass(true);
    s.set("Виртуализация", 0.75);
    s.set("Полоса 1313 Гц", -6.5);

    let back = State::parse(&s.format());
    assert_eq!(back, s);
}

#[test]
fn unknown_names_in_the_saved_state_are_skipped_silently() {
    // Сохранённое могло остаться от прежней раскладки ручек.
    let s = State::parse("bypass off\nСтарая ручка = 5\nВысота = 0.4\n.\n");
    assert_eq!(find(&s, "Высота"), 0.4);
    assert_eq!(s.list().len(), State::default().list().len());
}

#[test]
fn a_missing_file_yields_the_initial_state() {
    let s = State::read_from(Path::new("/такого/пути/нет"));
    assert_eq!(s, State::default());
}

fn find(s: &State, name: &str) -> f32 {
    s.list()
        .into_iter()
        .find(|(i, _)| i == name)
        .map(|(_, z)| z)
        .unwrap()
}
