use super::*;

#[test]
fn installer_screens_lower_to_views() {
    let l10n = Rc::new(Localizer::default());
    let welcome = welcome::screen(&l10n).expect("welcome markup");
    let readiness = Readiness::new(&l10n, DeviceStatus::demo()).expect("readiness markup");
    let environment = Environment::new(&l10n).expect("environment markup");
    assert_eq!(environment.manager_view().root().len(), 1);
    assert_eq!(environment.desktop_view().root().len(), 1);
    assert_eq!(welcome.view().root().len(), 1);
    assert_eq!(readiness.view(None).root().len(), 1);
    let keyboard = OnscreenKeyboard::new(&l10n).expect("keyboard selection markup");
    assert_eq!(keyboard.view().root().len(), 1);
    let packages = Packages::new(&l10n).expect("packages markup");
    assert_eq!(packages.view().root().len(), 1);
    let regional = Regional::new(&l10n).expect("regional settings markup");
    assert_eq!(regional.timezone_view().root().len(), 1);
    assert_eq!(regional.locales_view().root().len(), 1);
    let storage = Storage::new(&l10n, true).expect("storage markup");
    assert_eq!(storage.view().root().len(), 1);
    assert_eq!(
        storage.summary().as_deref(),
        Some("userdata · F2FS · 223.64 GiB · /userspace/archlinux")
    );
    let wifi = WifiSetup::new(&l10n, true).expect("Wi-Fi setup markup");
    assert_eq!(wifi.view().root().len(), 1);
}

#[test]
fn switching_language_updates_existing_screens_and_catalog_rows() {
    let l10n = Rc::new(Localizer::default());
    let welcome = welcome::screen(&l10n).expect("welcome markup");
    let packages = Packages::new(&l10n).expect("packages markup");
    assert!(format!("{:?}", welcome.view()).contains("Начать"));
    assert!(format!("{:?}", packages.view()).contains("Веб-браузер"));

    l10n.set_language(Language::English);
    packages.refresh_language();
    assert!(format!("{:?}", welcome.view()).contains("Install Arch Linux ARM"));
    assert!(format!("{:?}", packages.view()).contains("Web browser"));
    assert_eq!(
        l10n.with_value("wifi-joined", "Test network"),
        "Connected to “Test network”"
    );
}

#[test]
fn installer_layout_stays_centered_at_window_and_tablet_sizes() {
    use obscur_kit::{
        css::{compiler::StylesheetCompiler, parser::StylesheetParser, source::CssSource},
        geometry::Size,
        identity::RuntimeId,
        runtime::UiRuntime,
    };

    let l10n = Rc::new(Localizer::default());
    l10n.set_language(Language::English);
    let environment = Environment::new(&l10n).unwrap();
    let readiness = Readiness::new(&l10n, DeviceStatus::demo()).unwrap();
    let packages = Packages::new(&l10n).unwrap();
    let regional = Regional::new(&l10n).unwrap();
    let keyboard = OnscreenKeyboard::new(&l10n).unwrap();
    let welcome = welcome::screen(&l10n).unwrap();
    let wifi = WifiSetup::new(&l10n, true).unwrap();
    let password = WifiSetup::new(&l10n, true).unwrap();
    let account = Account::new(&l10n).unwrap();
    password
        .password
        .open(crate::wifi::AccessPoint::demo().remove(0));
    password.password.keyboard.show();
    let wifi_step = l10n
        .compile(
            include_str!("components/wifi_setup/wifi_step.okui"),
            ScreenData::new(),
        )
        .unwrap();
    let css = CssSource::anonymous(concat!(
        include_str!("setup.css"),
        "\n",
        include_str!("components/account/account.css"),
        "\n",
        include_str!("components/environment/environment.css"),
        "\n",
        include_str!("components/packages/packages.css"),
        "\n",
        include_str!("components/regional/regional.css"),
        "\n",
        include_str!("components/onscreen_keyboard/onscreen_keyboard.css"),
        "\n",
        include_str!("components/wifi_setup/wifi_setup.css"),
        "\n",
        include_str!("components/wifi_password/wifi_password.css"),
        "\n",
        include_str!("components/keyboard/keyboard.css"),
    ));
    let sheets = [StylesheetCompiler::new()
        .compile(&StylesheetParser::new(&css).parse())
        .matchable];

    for (width, height) in [(588.0, 530.0), (900.0, 620.0), (1463.0, 914.0)] {
        for device_step in [false, true] {
            let view = readiness.with_keyboard(
                account.view(device_step),
                None,
                password.password.keyboard.view(),
            );
            let mut runtime = UiRuntime::new(RuntimeId::from_raw(1), Size::new(width, height));
            runtime.set_custom_value_parser(Rc::new(
                obscur_kit::css::compiler::CustomValueCache::new(),
            ));
            let _ = runtime.render_now(&view, &sheets);
            for indicator in ["ssh-indicator", "battery-widget", "network-widget"] {
                assert_eq!(
                    nodes_with_class(&runtime, indicator).len(),
                    1,
                    "{indicator}"
                );
            }
            let bounds = |class| runtime.layout_boxes()[&nodes_with_class(&runtime, class)[0]];
            let fields = bounds("account-fields");
            let footer = bounds("setup-actions");
            let keyboard = bounds("osk");
            assert!(fields.size().height >= 46.0, "{width}×{height}: {fields:?}");
            assert!(fields.origin().y + fields.size().height <= footer.origin().y + 1.0);
            assert!(footer.origin().y + footer.size().height <= keyboard.origin().y + 1.0);
            assert!(keyboard.origin().y + keyboard.size().height <= height + 1.0);
        }
        for (view, action, scroller) in [
            (welcome.view(), "welcome-actions", None),
            (environment.manager_view(), "environment-actions", Some(4)),
            (environment.desktop_view(), "environment-actions", Some(5)),
            (keyboard.view(), "osk-choice-actions", None),
            (packages.view(), "package-footer", None),
            (regional.timezone_view(), "regional-actions", None),
            (regional.locales_view(), "regional-actions", None),
            (wifi_step.view(), "wifi-actions", None),
            (wifi_step.view(), "wifi-password-field", None),
            (readiness.view(None), "setup-actions", None),
        ] {
            let overlay = match action {
                "wifi-actions" => Some(wifi.installation_view()),
                "wifi-password-field" => Some(password.installation_view()),
                _ => None,
            };
            let view = readiness.with_indicators(view, overlay);
            let mut runtime = UiRuntime::new(RuntimeId::from_raw(1), Size::new(width, height));
            runtime.set_custom_value_parser(Rc::new(
                obscur_kit::css::compiler::CustomValueCache::new(),
            ));
            let _ = runtime.render_now(&view, &sheets);
            let node = nodes_with_class(&runtime, action)[0];
            let bounds = runtime.layout_boxes()[&node];
            let center = bounds.origin().x + bounds.size().width / 2.0;
            assert!(
                (center - width / 2.0).abs() < 1.0,
                "{action} at {width}: {bounds:?}"
            );
            assert!(
                bounds.origin().y + bounds.size().height <= height + 1.0,
                "{action} at {width}: {bounds:?}"
            );
            if action == "regional-actions" {
                let columns = nodes_with_class(&runtime, "regional-column");
                assert!((1..=2).contains(&columns.len()));
                let panel = if columns.len() == 2 {
                    let layout = nodes_with_class(&runtime, "locale-columns")[0];
                    runtime.layout_boxes()[&layout]
                } else {
                    runtime.layout_boxes()[&columns[0]]
                };
                assert!((panel.origin().x + panel.size().width / 2.0 - width / 2.0).abs() < 1.0);
                assert!(panel.origin().y + panel.size().height <= bounds.origin().y);
            }
            if action == "wifi-password-field" {
                let footer = nodes_with_class(&runtime, "wifi-actions")[0];
                let keyboard = nodes_with_class(&runtime, "osk")[0];
                let footer = runtime.layout_boxes()[&footer];
                let keyboard = runtime.layout_boxes()[&keyboard];
                assert!(footer.origin().y + footer.size().height <= keyboard.origin().y);
            }
            if let Some(count) = scroller {
                let scroll = nodes_with_class(&runtime, "environment-scroll")[0];
                let cards = nodes_with_class(&runtime, "environment-option");
                assert_eq!(cards.len(), count);
                let first = runtime.layout_boxes()[&cards[0]];
                let last = runtime.layout_boxes()[&cards[count - 1]];
                let content = runtime.scroll_metrics(scroll).unwrap().content_extent.width;
                let first_center = first.origin().x + first.size().width / 2.0;
                let last_center = last.origin().x + last.size().width / 2.0;
                assert!(
                    (first_center - width / 2.0).abs() < 1.0,
                    "carousel at {width}: {first:?}"
                );
                assert!(
                    (last_center - (content - width / 2.0)).abs() < 1.0,
                    "carousel at {width}: last {last:?}, content {content}"
                );
            }
        }
    }
}

fn nodes_with_class(
    runtime: &obscur_kit::runtime::UiRuntime,
    class: &str,
) -> Vec<obscur_kit::identity::NodeId> {
    use obscur_kit::view::view::{CLASS, ViewValue};

    let mut matches = Vec::new();
    let mut pending: Vec<_> = runtime.tree().root().into_iter().collect();
    while let Some(id) = pending.pop() {
        let node = runtime.tree().get(id).unwrap();
        if node.props().iter().any(|prop| {
            prop.name() == CLASS && matches!(prop.value(), ViewValue::Text(value) if value.split_whitespace().any(|name| name == class))
        }) {
            matches.push(id);
        }
        pending.extend(node.child_nodes().iter().rev().copied());
    }
    matches
}
