use super::*;
use obscur_kit::{
    css::{compiler::StylesheetCompiler, parser::StylesheetParser, source::CssSource},
    geometry::Size,
    identity::{NodeId, RuntimeId},
    runtime::UiRuntime,
    view::view::{ViewFragment, project_slots, realize_virtual_lists, virtual_scroll_resets},
};

#[test]
fn selecting_an_extra_locale_as_primary_removes_the_duplicate() {
    let regional = Regional::new(&std::rc::Rc::new(crate::ui::l10n::Localizer::default()))
        .expect("regional settings");
    regional.suggest_locale(Language::English);
    regional.set_offset(regional.offsets.binary_search(&10_800).unwrap() as f32);
    regional.select("add:ru_RU.UTF-8");
    assert_eq!(regional.summary().2, ["ru_RU.UTF-8"]);

    regional.select("zone:Europe/Moscow");
    choose_primary(&regional, "ru_RU.UTF-8");
    regional.select("add:ru_RU.UTF-8");
    assert_eq!(
        regional.summary(),
        (
            "Europe/Moscow".into(),
            "ru_RU.UTF-8".into(),
            vec![REQUIRED_LOCALE.into()]
        )
    );
}

#[test]
fn installer_language_only_changes_the_suggested_locale() {
    let l10n = Rc::new(Localizer::default());
    let regional = Regional::new(&l10n).expect("regional settings");
    assert_eq!(regional.summary().1, "ru_RU.UTF-8");

    regional.suggest_locale(Language::English);
    assert_eq!(regional.summary().1, "en_US.UTF-8");

    choose_primary(&regional, "de_DE.UTF-8");
    regional.suggest_locale(Language::Russian);
    assert_eq!(regional.summary().1, "de_DE.UTF-8");
}

#[test]
fn cities_match_the_offset_without_changing_the_saved_zone() {
    let l10n = Rc::new(Localizer::default());
    let regional = Regional::new(&l10n).expect("regional settings");
    regional.suggest_locale(Language::English);
    regional.select("zone:Europe/Moscow");
    assert_eq!(regional.summary().0, DEFAULT_ZONE);

    regional.set_offset(regional.offsets.binary_search(&10_800).unwrap() as f32);
    assert!(first_rows(regional.timezone_view()).contains("Moscow"));
    assert_eq!(regional.summary().0, DEFAULT_ZONE);
    regional.select("zone:Europe/Moscow");
    assert_eq!(regional.summary().0, "Europe/Moscow");

    regional.set_offset(regional.offsets.binary_search(&20_700).unwrap() as f32);
    assert!(first_rows(regional.timezone_view()).contains("Kathmandu"));
    assert_eq!(regional.summary().0, "Europe/Moscow");
}

#[test]
fn catalog_uses_dst_for_the_supplied_instant() {
    for (instant, expected) in [
        ("2026-01-15T12:00:00Z", 3_600),
        ("2026-07-15T12:00:00Z", 7_200),
    ] {
        let zones = catalog::time_zones(instant.parse().unwrap());
        assert!(zones[&expected].iter().any(|zone| zone == "Europe/Berlin"));
    }
    assert_eq!(catalog::utc_label(20_700), "UTC+05:45");
    assert_eq!(catalog::utc_label(-12_600), "UTC−03:30");
}

#[test]
fn locale_search_matches_the_translated_name_and_keeps_the_code() {
    let l10n = Rc::new(Localizer::default());
    let regional = Regional::new(&l10n).expect("regional settings");
    regional.filter_locales("РУССКИЙ");
    let view = first_rows(regional.locales_view());
    assert!(view.contains("ru_RU.UTF-8"));
    assert!(!view.contains("de_DE.UTF-8"));

    l10n.set_language(Language::English);
    regional.suggest_locale(Language::English);
    regional.filter_locales("german");
    let view = first_rows(regional.locales_view());
    assert!(view.contains("German"));
    assert!(view.contains("de_DE.UTF-8"));
}

fn first_rows(view: View) -> String {
    let view = realize_virtual_lists(view, &|_, count, _| 0..count.min(12), &mut |_, _| None);
    format!("{view:?}")
}

#[test]
fn city_and_locale_windows_scroll_and_reset_when_filtered() {
    let l10n = Rc::new(Localizer::default());
    let regional = Rc::new(Regional::new(&l10n).expect("regional settings"));
    regional.suggest_locale(Language::English);
    let mut runtime = UiRuntime::new(RuntimeId::from_raw(1), Size::new(900.0, 620.0));
    let source = CssSource::anonymous(concat!(
        include_str!("../../setup.css"),
        "\n",
        include_str!("regional.css"),
    ));
    let parsed = StylesheetParser::new(&source).parse();
    let sheets = [StylesheetCompiler::new().compile(&parsed).matchable];
    let timezone_view = || project_slots(regional.timezone_view(), &ViewFragment::new());
    let _ = runtime.render_now(&timezone_view(), &sheets);
    let city_list = virtual_scroll_resets(&timezone_view())[0].0;
    let cities = find_test_id(&runtime, runtime.tree().root().unwrap(), "timezone-cities")
        .expect("city scroller");
    let first_window = runtime
        .virtual_window(city_list)
        .expect("initial city window");
    let last_city = format!("regional-zone:{}", regional.cities().last().unwrap());
    assert!(first_window.end < regional.cities().len());
    assert!(find_test_id(&runtime, cities, &last_city).is_none());

    runtime.set_scroll_top(cities, f32::MAX);
    let _ = runtime.render_now(&timezone_view(), &sheets);
    assert!(runtime.virtual_window(city_list).unwrap().start > first_window.start);
    let row = find_test_id(&runtime, cities, &last_city).expect("last city is now mounted");
    assert_eq!(
        runtime.layout_boxes()[&row].size().height,
        super::virtual_rows::ROW_HEIGHT_PX as f32
    );

    let slider = find_test_id(
        &runtime,
        runtime.tree().root().unwrap(),
        "timezone-offset-slider",
    )
    .unwrap();
    let bounds = runtime.layout_boxes()[&slider];
    let choose = Rc::clone(&regional);
    runtime.on_value_input(
        InternedSymbol::named("regional_zone_offset"),
        move |low, _| {
            choose.set_offset(low);
        },
    );
    use obscur_kit::geometry::Point;
    use obscur_kit::interaction::pointer::{
        PointerDevice, PointerEvent, PointerEventKind, PointerId,
    };
    runtime.handle_pointer(
        PointerEvent::new(
            PointerId::MOUSE,
            PointerDevice::Mouse,
            PointerEventKind::Down,
            Point::new(
                bounds.origin().x + bounds.size().width - 8.0,
                bounds.origin().y + bounds.size().height / 2.0,
            ),
        )
        .as_trusted(),
    );
    assert_eq!(regional.offset_index(), regional.offsets.len() - 1);
    let _ = runtime.render_now(&timezone_view(), &sheets);
    assert_eq!(runtime.scroll_top(cities), 0.0);
    assert!(find_test_id(&runtime, cities, &last_city).is_none());
    assert_eq!(regional.summary().0, DEFAULT_ZONE);
    let view = || project_slots(regional.locales_view(), &ViewFragment::new());
    let _ = runtime.render_now(&view(), &sheets);
    let list = virtual_scroll_resets(&view())[0].0;
    let scroller = find_test_id(
        &runtime,
        runtime.tree().root().expect("mounted screen"),
        "regional-locales",
    )
    .expect("locale scroller");
    let initial = runtime.virtual_window(list).expect("locale window");
    assert!(initial.end < regional.locales.len());

    runtime.set_scroll_top(scroller, 62.0 * 25.0);
    let _ = runtime.render_now(&view(), &sheets);
    let scrolled = runtime.virtual_window(list).expect("scrolled window");
    assert!(scrolled.start > initial.start);

    regional.filter_locales("de_DE");
    let _ = runtime.render_now(&view(), &sheets);
    assert_eq!(runtime.scroll_top(scroller), 0.0);
    let row = find_test_id(&runtime, scroller, "regional-add:de_DE.UTF-8")
        .expect("filtered locale is mounted");
    assert_eq!(
        runtime.layout_boxes()[&row].size().height,
        super::virtual_rows::ROW_HEIGHT_PX as f32
    );
    choose_primary(&regional, "de_DE.UTF-8");
    assert_eq!(regional.summary().1, "de_DE.UTF-8");
}

fn find_test_id(runtime: &UiRuntime, id: NodeId, target: &str) -> Option<NodeId> {
    let node = runtime.tree().get(id)?;
    if node.props().iter().any(|prop| {
        prop.name() == TEST_ID
            && matches!(prop.value(), ViewValue::Text(value) if value.as_ref() == target)
    }) {
        return Some(id);
    }
    node.child_nodes()
        .iter()
        .find_map(|child| find_test_id(runtime, *child, target))
}

#[test]
fn slider_moves_between_offsets_without_rebuilding_cities() {
    let l10n = Rc::new(Localizer::default());
    let regional = Regional::new(&l10n).expect("regional settings");
    let index = regional.offset_index();
    let reset = regional.cities_reset.get();
    regional.set_offset(index as f32 + 0.25);
    assert_eq!(regional.offset_position.get(), index as f32 + 0.25);
    assert_eq!(regional.offset_index(), index);
    assert_eq!(regional.cities_reset.get(), reset);
    regional.set_offset(index as f32 + 0.75);
    assert_eq!(regional.offset_index(), index + 1);
    assert_ne!(regional.cities_reset.get(), reset);
}

#[test]
fn release_snaps_to_the_nearest_tick_and_updates_cities() {
    let regional = Regional::new(&Rc::new(Localizer::default())).expect("regional settings");
    let previous = regional.city_offset_index.get();
    let reset = regional.cities_reset.get();
    regional.offset_drag.set(Some(PointerId::MOUSE));
    regional.set_offset(previous as f32 + 1.25);
    assert_eq!(regional.offset_index(), previous + 1);
    assert_eq!(regional.city_offset_index.get(), previous);
    assert_eq!(regional.cities_reset.get(), reset);
    assert!(regional.end_offset_drag(PointerId::MOUSE));
    assert_eq!(regional.offset_position.get(), (previous + 1) as f32);
    assert_eq!(regional.city_offset_index.get(), previous + 1);
    assert_ne!(regional.cities_reset.get(), reset);
}

#[test]
fn installer_language_seeds_the_slider_without_overwriting_an_explicit_zone() {
    let regional = Regional::new(&Rc::new(Localizer::default())).expect("regional settings");
    assert_eq!(regional.offsets[regional.offset_index()], 10_800);
    assert_eq!(regional.summary().0, DEFAULT_ZONE);
    regional.suggest_locale(Language::English);
    assert_eq!(regional.offsets[regional.offset_index()], 0);
    regional.suggest_locale(Language::Russian);
    regional.select("zone:Europe/Moscow");
    regional.suggest_locale(Language::English);
    assert_eq!(regional.offsets[regional.offset_index()], 10_800);
    assert_eq!(regional.summary().0, "Europe/Moscow");
}

#[test]
fn english_is_required_and_is_listed_only_once() {
    let l10n = Rc::new(Localizer::default());
    let regional = Regional::new(&l10n).expect("regional settings");
    assert_eq!(regional.summary().2, [REQUIRED_LOCALE]);
    regional.select("remove:en_US.UTF-8");
    assert_eq!(regional.summary().2, [REQUIRED_LOCALE]);
    choose_primary(&regional, "en_US.UTF-8");
    assert_eq!(regional.summary().1, REQUIRED_LOCALE);
    assert_eq!(regional.summary().2, ["ru_RU.UTF-8"]);
    choose_primary(&regional, "de_DE.UTF-8");
    assert_eq!(regional.summary().2, [REQUIRED_LOCALE, "ru_RU.UTF-8"]);

    regional.filter_locales("en_US");
    assert!(first_rows(regional.locales_view()).contains("Всегда"));
}

#[test]
fn chosen_city_suggests_a_supported_locale_until_the_user_overrides_it() {
    let l10n = Rc::new(Localizer::default());
    let regional = Regional::new(&l10n).expect("regional settings");
    let berlin = regional
        .zones
        .values()
        .position(|cities| cities.iter().any(|city| city == "Europe/Berlin"))
        .expect("Berlin in zoneinfo");
    regional.set_offset(berlin as f32);
    assert_eq!(regional.summary().1, "ru_RU.UTF-8");
    regional.select("zone:Europe/Berlin");
    assert_eq!(regional.summary().1, "de_DE.UTF-8");
    assert_eq!(regional.summary().2, [REQUIRED_LOCALE]);
    regional.suggest_locale(Language::English);
    assert_eq!(regional.summary().1, "de_DE.UTF-8");

    choose_primary(&regional, "ru_RU.UTF-8");
    regional.set_offset(regional.offsets.binary_search(&0).unwrap() as f32);
    regional.select("zone:Etc/UTC");
    assert_eq!(regional.summary().1, "ru_RU.UTF-8");
}

fn choose_primary(regional: &Regional, id: &str) {
    regional.select(&format!("add:{id}"));
    regional.selection.borrow_mut().move_to(id, 0);
    regional.publish_selected_locales();
}

#[test]
fn locale_drag_order_decides_primary_and_keeps_the_required_locale() {
    let regional = Regional::new(&Rc::new(Localizer::default())).unwrap();
    regional.select("add:de_DE.UTF-8");
    regional.select("add:de_DE.UTF-8");
    assert!(regional.selection.borrow_mut().move_to("de_DE.UTF-8", 0));
    assert_eq!(regional.summary().1, "de_DE.UTF-8");
    assert_eq!(regional.summary().2, ["ru_RU.UTF-8", REQUIRED_LOCALE]);
    regional.select("remove:de_DE.UTF-8");
    assert_eq!(regional.summary().1, "ru_RU.UTF-8");
    regional.select("remove:en_US.UTF-8");
    assert_eq!(regional.summary().2, [REQUIRED_LOCALE]);
}

#[test]
fn a_settled_locale_can_be_dragged_again() {
    use obscur_kit::motion::{track::Easing, transition::SharedElementKey};

    let regional = Regional::new(&Rc::new(Localizer::default())).unwrap();
    let mut runtime = UiRuntime::new(RuntimeId::from_raw(1), Size::new(900.0, 620.0));
    let css = CssSource::anonymous(concat!(
        include_str!("../../setup.css"),
        "\n",
        include_str!("regional.css"),
    ));
    let mut pipeline = obscur_kit::bootstrap::CssPipeline::new();
    pipeline.install(&mut runtime, &[css]);
    let sheets = pipeline.sheets();
    let view = || project_slots(regional.locales_view(), &ViewFragment::new());
    let _ = runtime.render_now(&view(), sheets);
    let key = "locale-sort:ru_RU.UTF-8";
    let row = find_test_id(&runtime, runtime.tree().root().unwrap(), key).unwrap();
    let surface = runtime.tree().get(row).unwrap().child_nodes()[0];
    assert!(runtime.queue_shared_element(
        surface,
        SharedElementKey::new(key),
        0.15,
        Easing::EaseOut
    ));
    assert!(regional.selection.borrow_mut().move_to("ru_RU.UTF-8", 1));
    regional.publish_selected_locales();
    let _ = runtime.render_now(&view(), sheets);
    runtime.advance_motion(0.2);
    let _ = runtime.render_now(&view(), sheets);
    let baseline = runtime.presented_physical_bounds(surface).unwrap().origin.y;
    regional.publish_drag_preview(Some((1, 0, -32.0, 70.0)));
    let _ = runtime.render_now(&view(), sheets);
    let dragged = runtime.presented_physical_bounds(surface).unwrap().origin.y;
    assert!(
        (dragged - baseline + 32.0).abs() < 1.0,
        "{baseline} -> {dragged}"
    );
}
