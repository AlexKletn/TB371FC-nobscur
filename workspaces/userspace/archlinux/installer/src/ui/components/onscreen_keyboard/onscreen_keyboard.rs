use crate::ui::l10n::Localizer;
use std::{cell::Cell, rc::Rc};

use obscur_kit::{
    App, OkuiScreen, ScreenData, ScreenError, ScreenRow,
    identity::InternedSymbol,
    interaction::event::UiEvent,
    runtime::frame::FrameReason,
    view::view::{TEST_ID, View, ViewValue},
};

use super::keyboard_option::KeyboardOption;

pub(crate) struct OnscreenKeyboard {
    screen: OkuiScreen,
    data: ScreenData,
    l10n: Rc<Localizer>,
    selected: Cell<usize>,
}

impl OnscreenKeyboard {
    pub fn new(l10n: &Rc<Localizer>) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        publish(l10n, &data, 0);
        let screen = l10n.compile(include_str!("onscreen_keyboard.okui"), data.clone())?;
        Ok(Self {
            screen,
            data,
            l10n: Rc::clone(l10n),
            selected: Cell::new(0),
        })
    }

    pub fn view(&self) -> View {
        self.screen.view()
    }

    pub fn bind(self: &Rc<Self>, app: App) -> App {
        let keyboard = Rc::clone(self);
        let control = app.control();
        app.on_command(
            InternedSymbol::named("select_onscreen_keyboard"),
            move |event: &mut UiEvent| {
                let Some(target) = event.target() else {
                    return;
                };
                let keyboard = Rc::clone(&keyboard);
                control.with_runtime(move |runtime| {
                    let mut current = Some(target);
                    while let Some(node) = current.and_then(|id| runtime.tree().get(id)) {
                        let index = node.props().iter().find_map(|prop| {
                            if prop.name() == TEST_ID
                                && let ViewValue::Text(value) = prop.value()
                            {
                                let id = value.strip_prefix("keyboard-option-")?;
                                return KeyboardOption::ALL
                                    .iter()
                                    .position(|option| option.id == id);
                            }
                            None
                        });
                        if let Some(index) = index {
                            keyboard.selected.set(index);
                            keyboard.refresh_language();
                            runtime.request_frame(FrameReason::UiCommit);
                            return;
                        }
                        current = node.logical_parent().parent();
                    }
                });
            },
        )
    }

    pub fn refresh_language(&self) {
        publish(&self.l10n, &self.data, self.selected.get());
    }

    pub fn selected_id(&self) -> &'static str {
        KeyboardOption::ALL[self.selected.get()].id
    }

    pub fn summary(&self) -> String {
        let option = &KeyboardOption::ALL[self.selected.get()];
        label(&self.l10n, option.name)
    }
}

fn publish(l10n: &Localizer, data: &ScreenData, selected: usize) {
    let option = &KeyboardOption::ALL[selected];
    data.set("keyboard_name", label(l10n, option.name));
    data.set("keyboard_platform", label(l10n, option.platform));
    data.set("keyboard_description", l10n.text(option.description));
    data.set("keyboard_preview", option.preview);
    data.set("has_keyboard_preview", !option.preview.is_empty());
    let rows: Vec<_> = KeyboardOption::ALL
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let active = index == selected;
            let class = if active {
                "osk-option osk-option-selected"
            } else {
                "osk-option"
            };
            let marker = if active {
                "lucide/circle-check.svg"
            } else {
                "lucide/circle.svg"
            };
            [
                ("id".into(), ViewValue::from(option.id)),
                (
                    "target".into(),
                    ViewValue::from(format!("keyboard-option-{}", option.id)),
                ),
                ("name".into(), ViewValue::from(label(l10n, option.name))),
                (
                    "platform".into(),
                    ViewValue::from(label(l10n, option.platform)),
                ),
                ("class".into(), ViewValue::from(class)),
                ("marker".into(), ViewValue::from(marker)),
                ("selected".into(), ViewValue::from(active)),
            ]
            .into_iter()
            .collect::<ScreenRow>()
        })
        .collect();
    data.set_rows("keyboard_options", rows);
}

fn label(l10n: &Localizer, name: &str) -> String {
    name.strip_prefix('@')
        .map_or_else(|| name.into(), |key| l10n.text(key))
}
