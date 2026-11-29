use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use obscur_kit::{
    App, RenderBackend, ScreenData, identity::InternedSymbol, localization::locale::LanguageTag,
};

use crate::device::DeviceStatus;
use crate::power_events::PowerEvents;
use crate::wifi_status::WifiStatus;

use super::l10n::{Language, Localizer};

use super::components::{
    account::Account, environment::Environment, onscreen_keyboard::OnscreenKeyboard,
    packages::Packages, readiness::Readiness, regional::Regional, storage::Storage, welcome,
    wifi_setup::WifiSetup,
};

#[cfg(test)]
#[path = "app.tests.rs"]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Welcome,
    Wifi,
    DisplayManager,
    Desktop,
    OnscreenKeyboard,
    Packages,
    Timezone,
    Locales,
    Storage,
    Account,
    DeviceName,
    Readiness,
}

pub(crate) fn run(demo: bool) -> Result<(), Box<dyn std::error::Error>> {
    let read_status = if demo {
        DeviceStatus::demo
    } else {
        DeviceStatus::read
    };
    let title = if demo { "Nobscur — Demo" } else { "Nobscur" };
    let l10n = Rc::new(Localizer::default());
    let welcome = welcome::screen(&l10n)?;
    let readiness = Rc::new(Readiness::new(&l10n, read_status())?);
    let environment = Rc::new(Environment::new(&l10n)?);
    let environment_choice = Rc::clone(&environment);
    let review = Rc::clone(&readiness);
    let onscreen_keyboard = Rc::new(OnscreenKeyboard::new(&l10n)?);
    let keyboard_choice = Rc::clone(&onscreen_keyboard);
    let keyboard_review = Rc::clone(&readiness);
    let packages = Rc::new(Packages::new(&l10n)?);
    let package_choice = Rc::clone(&packages);
    let package_review = Rc::clone(&readiness);
    let regional = Rc::new(Regional::new(&l10n)?);
    let regional_choice = Rc::clone(&regional);
    let regional_review = Rc::clone(&readiness);
    let storage = Rc::new(Storage::new(&l10n, demo)?);
    let storage_choice = Rc::clone(&storage);
    let storage_review = Rc::clone(&readiness);
    let account = Rc::new(Account::new(&l10n)?);
    let account_choice = Rc::clone(&account);
    let device_choice = Rc::clone(&account);
    let account_review = Rc::clone(&readiness);
    let install_account = Rc::clone(&account);
    let install_environment = Rc::clone(&environment);
    let install_keyboard = Rc::clone(&onscreen_keyboard);
    let install_packages = Rc::clone(&packages);
    let install_regional = Rc::clone(&regional);
    let install_storage = Rc::clone(&storage);
    let install_l10n = Rc::clone(&l10n);
    let install_review = Rc::clone(&readiness);
    let install_prompt = Rc::clone(&readiness);
    let install_cancel = Rc::clone(&readiness);
    let wifi_step = l10n.compile(
        include_str!("components/wifi_setup/wifi_step.okui"),
        ScreenData::new(),
    )?;
    let page = Rc::new(Cell::new(Page::Welcome));
    let manager_back = Rc::clone(&page);
    let manager_next = Rc::clone(&page);
    let desktop_back = Rc::clone(&page);
    let desktop_next = Rc::clone(&page);
    let keyboard_back = Rc::clone(&page);
    let keyboard_next = Rc::clone(&page);
    let packages_back = Rc::clone(&page);
    let packages_next = Rc::clone(&page);
    let timezone_back = Rc::clone(&page);
    let locales_next = Rc::clone(&page);
    let timezone_next = Rc::clone(&page);
    let locales_back = Rc::clone(&page);
    let storage_back = Rc::clone(&page);
    let storage_next = Rc::clone(&page);
    let account_back = Rc::clone(&page);
    let account_next = Rc::clone(&page);
    let device_next = Rc::clone(&page);
    let account_back_from = Rc::clone(&page);
    let start_page = Rc::clone(&page);
    let back_page = Rc::clone(&page);
    let close_page = Rc::clone(&page);
    let open_page = Rc::clone(&page);
    let dirty = Arc::new(AtomicBool::new(false));
    let event_flag = Arc::clone(&dirty);
    let active_network = Arc::new(Mutex::new(None));
    let observed_network = Arc::clone(&active_network);
    let power_events = Rc::new(RefCell::new(None));
    let monitor = Rc::clone(&power_events);
    let wifi = Rc::new(WifiSetup::new(&l10n, demo)?);
    let account_back_wifi = Rc::clone(&wifi);
    let device_next_wifi = Rc::clone(&wifi);
    let account_next_wifi = Rc::clone(&wifi);
    let wifi_open = Rc::clone(&wifi);
    let wifi_scan = Rc::clone(&wifi);
    let wifi_close = Rc::clone(&wifi);
    let start_wifi = Rc::clone(&wifi);
    let wifi_worker = Rc::clone(&wifi);
    let demo_connected = Rc::new(Cell::new(false));
    let start_demo = Rc::clone(&demo_connected);

    let app = packages.bind(environment.bind(super::wifi_commands::bind(App::new(title), &wifi)));
    let app = account.bind(storage.bind(app));
    let display_l10n = Rc::clone(&l10n);
    let mut app = regional.bind(onscreen_keyboard.bind(app));
    app.control().with_runtime(|runtime| {
        runtime.set_locale(
            &LanguageTag::parse(Language::default().tag()).expect("valid language tag"),
        );
    });
    for (command, language) in [
        ("language_ru", Language::Russian),
        ("language_en", Language::English),
    ] {
        let l10n = Rc::clone(&l10n);
        let regional = Rc::clone(&regional);
        let keyboard = Rc::clone(&onscreen_keyboard);
        let packages = Rc::clone(&packages);
        let wifi = Rc::clone(&wifi);
        let dirty = Arc::clone(&dirty);
        let control = app.control();
        app = app.on_command(InternedSymbol::named(command), move || {
            l10n.set_language(language);
            control.with_runtime(move |runtime| {
                runtime
                    .set_locale(&LanguageTag::parse(language.tag()).expect("valid language tag"));
            });
            regional.suggest_locale(language);
            keyboard.refresh_language();
            packages.refresh_language();
            wifi.refresh_language();
            dirty.store(true, Ordering::Release);
        });
    }
    super::assets::install(&app.control());
    app.app_id("org.nobscur.Installer")
        .with_renderer(RenderBackend::Lyon)
        .with_size(900.0, 620.0)
        .with_min_size(588.0, 530.0)
        .with_decorations(demo)
        .stylesheet(include_str!("setup.css"))
        .stylesheet(include_str!("components/account/account.css"))
        .stylesheet(include_str!("components/regional/regional.css"))
        .stylesheet(include_str!("components/storage/storage.css"))
        .stylesheet(include_str!("components/environment/environment.css"))
        .stylesheet(include_str!("components/packages/packages.css"))
        .stylesheet(include_str!(
            "components/onscreen_keyboard/onscreen_keyboard.css"
        ))
        .stylesheet(include_str!("components/battery/battery.css"))
        .stylesheet(include_str!("components/network/network.css"))
        .stylesheet(include_str!("components/wifi_setup/wifi_setup.css"))
        .stylesheet(include_str!("components/wifi_password/wifi_password.css"))
        .stylesheet(include_str!("components/keyboard/keyboard.css"))
        .on_window_waker(move |wake| {
            let wake: Arc<dyn Fn() -> bool + Send + Sync> = Arc::from(wake);
            wifi_worker.set_waker(Arc::clone(&wake));
            if !demo {
                monitor.replace(Some(PowerEvents::start(move || {
                    let name = crate::wifi::connected_name();
                    *observed_network.lock().expect("Wi-Fi name lock") = name;
                    event_flag.store(true, Ordering::Release);
                    wake()
                })));
            }
        })
        .view(move || {
            let connected = wifi.apply_updates();
            if demo && connected {
                demo_connected.set(true);
            }
            if connected || dirty.swap(false, Ordering::AcqRel) {
                let mut status = read_status();
                if demo_connected.get() {
                    status.wifi = WifiStatus::Connected;
                    status.ssh.address = Some(std::net::Ipv4Addr::new(192, 0, 2, 156));
                }
                status.wifi_name = if demo || connected {
                    wifi.connected_name()
                } else {
                    active_network
                        .lock()
                        .expect("Wi-Fi name lock")
                        .clone()
                        .or_else(|| wifi.connected_name())
                };
                if page.get() == Page::Wifi
                    && !wifi.is_connecting()
                    && matches!(status.wifi, WifiStatus::Connected)
                {
                    wifi.close();
                    page.set(Page::DisplayManager);
                }
                readiness.refresh(&display_l10n, status);
            }
            match page.get() {
                Page::Welcome => readiness.with_indicators(welcome.view(), wifi.overlay()),
                Page::Wifi => {
                    readiness.with_indicators(wifi_step.view(), Some(wifi.installation_view()))
                }
                Page::DisplayManager => {
                    readiness.with_indicators(environment.manager_view(), wifi.overlay())
                }
                Page::Desktop => {
                    readiness.with_indicators(environment.desktop_view(), wifi.overlay())
                }
                Page::OnscreenKeyboard => {
                    readiness.with_indicators(onscreen_keyboard.view(), wifi.overlay())
                }
                Page::Packages => readiness.with_indicators(packages.view(), wifi.overlay()),
                Page::Timezone => {
                    readiness.with_indicators(regional.timezone_view(), wifi.overlay())
                }
                Page::Locales => readiness.with_indicators(regional.locales_view(), wifi.overlay()),
                Page::Storage => readiness.with_indicators(storage.view(), wifi.overlay()),
                Page::Account | Page::DeviceName => {
                    let overlay = wifi.overlay();
                    let keyboard = if overlay.is_none() {
                        wifi.password.keyboard.view()
                    } else {
                        None
                    };
                    readiness.with_keyboard(
                        account.view(page.get() == Page::DeviceName),
                        overlay,
                        keyboard,
                    )
                }
                Page::Readiness => readiness.view(wifi.overlay()),
            }
        })
        .on_command(InternedSymbol::named("start_installation"), move || {
            if start_demo.get() || matches!(read_status().wifi, WifiStatus::Connected) {
                start_page.set(Page::DisplayManager);
            } else {
                start_wifi.scan();
                start_page.set(Page::Wifi);
            }
        })
        .on_command(InternedSymbol::named("go_back"), move || {
            back_page.set(Page::DeviceName);
        })
        .on_command(InternedSymbol::named("display_manager_back"), move || {
            manager_back.set(Page::Welcome);
        })
        .on_command(InternedSymbol::named("display_manager_next"), move || {
            manager_next.set(Page::Desktop);
        })
        .on_command(InternedSymbol::named("desktop_back"), move || {
            desktop_back.set(Page::DisplayManager);
        })
        .on_command(InternedSymbol::named("desktop_next"), move || {
            if environment_choice.is_complete() {
                review.set_environment(environment_choice.summary());
                desktop_next.set(Page::OnscreenKeyboard);
            }
        })
        .on_command(InternedSymbol::named("keyboard_back"), move || {
            keyboard_back.set(Page::Desktop);
        })
        .on_command(InternedSymbol::named("keyboard_next"), move || {
            keyboard_review.set_onscreen_keyboard(keyboard_choice.summary());
            keyboard_next.set(Page::Packages);
        })
        .on_command(InternedSymbol::named("packages_back"), move || {
            packages_back.set(Page::OnscreenKeyboard);
        })
        .on_command(InternedSymbol::named("packages_next"), move || {
            package_review.set_packages(package_choice.selected().len());
            packages_next.set(Page::Timezone);
        })
        .on_command(InternedSymbol::named("timezone_back"), move || {
            timezone_back.set(Page::Packages);
        })
        .on_command(InternedSymbol::named("timezone_next"), move || {
            timezone_next.set(Page::Locales);
        })
        .on_command(InternedSymbol::named("locales_back"), move || {
            locales_back.set(Page::Timezone);
        })
        .on_command(InternedSymbol::named("locales_next"), move || {
            regional_review.set_regional(regional_choice.summary());
            locales_next.set(Page::Storage);
        })
        .on_command(InternedSymbol::named("storage_back"), move || {
            storage_back.set(Page::Locales);
        })
        .on_command(InternedSymbol::named("storage_next"), move || {
            if let Some(summary) = storage_choice.summary() {
                storage_review.set_storage(summary);
                storage_next.set(Page::Account);
            }
        })
        .on_command(InternedSymbol::named("account_back"), move || {
            account_back_wifi.password.keyboard.hide();
            account_back.set(if account_back_from.get() == Page::DeviceName {
                Page::Account
            } else {
                Page::Storage
            });
        })
        .on_command(InternedSymbol::named("account_next"), move || {
            if account_choice.has_username() {
                account_next_wifi.password.keyboard.hide();
                account_next.set(Page::DeviceName);
            }
        })
        .on_command(InternedSymbol::named("device_next"), move || {
            if let Some((username, hostname)) = device_choice.summary() {
                device_next_wifi.password.keyboard.hide();
                account_review.set_account(username, hostname);
                device_next.set(Page::Readiness);
            }
        })
        .on_command(InternedSymbol::named("install_review"), move || {
            install_prompt.confirm_install(true);
        })
        .on_command(InternedSymbol::named("install_cancel"), move || {
            install_cancel.confirm_install(false);
        })
        .on_command(InternedSymbol::named("install_confirm"), move || {
            let Some((username, hostname)) = install_account.summary() else {
                return;
            };
            let manager = install_environment.selected_manager();
            if !demo && !matches!(manager, "gdm" | "sddm") {
                install_review.install_message(install_l10n.text("install-unsupported-dm"));
                return;
            }
            if !demo && install_storage.includes_android() {
                install_review.install_message(install_l10n.text("install-unsupported-android"));
                return;
            }
            let (zone, primary, extras) = install_regional.summary();
            let mut plan = vec![username, hostname, zone, primary];
            plan.extend(extras);
            plan.push("--".to_owned());
            plan.push(format!("--dm={manager}"));
            plan.extend(
                super::installation::packages(
                    install_environment.selected_desktops(),
                    install_keyboard.selected_id(),
                    install_packages.selected(),
                )
                .into_iter()
                .map(str::to_owned),
            );
            let error = install_account.with_password(|password| {
                super::installation::open(install_l10n.language(), demo, &plan, password)
            });
            install_review.install_message(
                install_l10n.with_value("install-start-error", &error.to_string()),
            );
        })
        .on_command(InternedSymbol::named("wifi_open"), move || {
            if open_page.get() != Page::Wifi {
                wifi_open.open();
            }
        })
        .on_command(InternedSymbol::named("wifi_close"), move || {
            wifi_close.close();
            if close_page.get() == Page::Wifi {
                close_page.set(Page::Welcome);
            }
        })
        .on_command(InternedSymbol::named("wifi_scan"), move || wifi_scan.scan())
        .run()?;
    Ok(())
}
