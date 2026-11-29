use std::rc::Rc;

use obscur_kit::{
    App, AppControl,
    identity::InternedSymbol,
    interaction::{
        command::{KeyEvent, LogicalKey, NamedKey, PhysicalKey},
        event::UiEvent,
    },
    runtime::{UiRuntime, frame::FrameReason},
    text::ime::TextInputUpdate,
    view::view::{TEST_ID, ViewValue},
};

use super::components::wifi_setup::WifiSetup;

pub(super) fn bind(app: App, wifi: &Rc<WifiSetup>) -> App {
    let edit = Rc::clone(wifi);
    app.control().with_runtime(move |runtime| {
        runtime.on_text_input(InternedSymbol::named("wifi_password_input"), move |text| {
            edit.password.edit(text);
        });
    });

    let select = Rc::clone(wifi);
    let key = Rc::clone(wifi);
    let keyboard = Rc::clone(wifi);
    let select_control = app.control();
    let key_control = app.control();
    let submit = Rc::clone(wifi);
    let cancel = Rc::clone(wifi);
    let show = Rc::clone(wifi);
    let hide = Rc::clone(wifi);
    let retry = Rc::clone(wifi);
    let dismiss = Rc::clone(wifi);
    let app = app
        .on_command(InternedSymbol::named("wifi_retry"), move || retry.retry())
        .on_command(InternedSymbol::named("wifi_dismiss_failure"), move || {
            dismiss.dismiss_failure()
        })
        .on_command(
            InternedSymbol::named("wifi_select"),
            move |event: &mut UiEvent| {
                route(
                    event,
                    &select_control,
                    &select,
                    "wifi-network-",
                    |wifi, _, index| wifi.connect(index),
                );
            },
        )
        .on_command(
            InternedSymbol::named("osk_key"),
            move |event: &mut UiEvent| {
                event.prevent_default();
                route(
                    event,
                    &key_control,
                    &key,
                    "osk-key-",
                    |wifi, runtime, key| {
                        if let Some(character) = u32::try_from(key).ok().and_then(char::from_u32) {
                            insert(runtime, character);
                            wifi.password.keyboard.accept(character);
                        }
                    },
                );
            },
        )
        .on_command(
            InternedSymbol::named("wifi_password_keyboard"),
            move |event: &mut UiEvent| {
                if !keyboard.password.is_open() {
                    return;
                }
                let Some(key) = event.key().filter(|key| key.pressed) else {
                    return;
                };
                match key.logical.and_then(|logical| logical.named_key()) {
                    Some(NamedKey::Enter) => keyboard.submit_password(),
                    Some(NamedKey::Escape) => keyboard.password.cancel(),
                    _ => return,
                }
                event.prevent_default();
            },
        )
        .on_command(InternedSymbol::named("osk_show"), move || {
            show.password.keyboard.show()
        })
        .on_command(
            InternedSymbol::named("osk_hide"),
            move |event: &mut UiEvent| {
                event.prevent_default();
                hide.password.keyboard.hide();
            },
        )
        .on_command(InternedSymbol::named("wifi_password_cancel"), move || {
            cancel.password.cancel()
        })
        .on_command(InternedSymbol::named("wifi_password_submit"), move || {
            submit.submit_password()
        });

    let app = panel_action(app, wifi, "osk_shift", |wifi, _| {
        wifi.password.keyboard.toggle_shift()
    });
    let app = panel_action(app, wifi, "osk_symbols", |wifi, _| {
        wifi.password.keyboard.toggle_symbols()
    });
    let app = panel_action(app, wifi, "osk_language", |wifi, _| {
        wifi.password.keyboard.toggle_language()
    });
    let app = panel_action(app, wifi, "osk_space", |_, runtime| insert(runtime, ' '));
    let app = panel_action(app, wifi, "osk_erase", |_, runtime| {
        send_key(runtime, PhysicalKey::Backspace, NamedKey::Backspace);
    });
    let app = panel_action(app, wifi, "osk_delete", |_, runtime| {
        send_key(runtime, PhysicalKey::Delete, NamedKey::Delete);
    });
    let app = panel_action(app, wifi, "osk_left", |_, runtime| {
        send_key(runtime, PhysicalKey::ArrowLeft, NamedKey::ArrowLeft);
    });
    panel_action(app, wifi, "osk_right", |_, runtime| {
        send_key(runtime, PhysicalKey::ArrowRight, NamedKey::ArrowRight);
    })
}

fn panel_action(
    app: App,
    wifi: &Rc<WifiSetup>,
    command: &'static str,
    action: fn(&WifiSetup, &mut UiRuntime),
) -> App {
    let control = app.control();
    let wifi = Rc::clone(wifi);
    app.on_command(
        InternedSymbol::named(command),
        move |event: &mut UiEvent| {
            event.prevent_default();
            let wifi = Rc::clone(&wifi);
            control.with_runtime(move |runtime| {
                action(&wifi, runtime);
                runtime.request_frame(FrameReason::UiCommit);
            });
        },
    )
}

fn insert(runtime: &mut UiRuntime, character: char) {
    if let Some(target) = runtime.text_input_target() {
        runtime.apply_text_input_update(
            target,
            TextInputUpdate {
                commit: Some(character.to_string().into_boxed_str()),
                ..Default::default()
            },
        );
    }
}

fn send_key(runtime: &mut UiRuntime, physical: PhysicalKey, key: NamedKey) {
    if runtime.text_input_target().is_some() {
        runtime.handle_key(KeyEvent::press(physical, Some(LogicalKey::named(key))));
    }
}

fn route(
    event: &UiEvent,
    control: &AppControl,
    wifi: &Rc<WifiSetup>,
    prefix: &'static str,
    action: impl FnOnce(&WifiSetup, &mut UiRuntime, usize) + 'static,
) {
    let Some(target) = event.target else {
        return;
    };
    let wifi = Rc::clone(wifi);
    control.with_runtime(move |runtime| {
        let mut current = Some(target);
        let mut index = None;
        while let Some(node) = current.and_then(|id| runtime.tree().get(id)) {
            index = node.props().iter().find_map(|prop| {
                if prop.name() == TEST_ID
                    && let ViewValue::Text(value) = prop.value()
                {
                    return value.strip_prefix(prefix)?.parse::<usize>().ok();
                }
                None
            });
            if index.is_some() {
                break;
            }
            current = node.logical_parent().parent();
        }
        if let Some(index) = index {
            action(&wifi, runtime, index);
            runtime.request_frame(FrameReason::UiCommit);
        }
    });
}
