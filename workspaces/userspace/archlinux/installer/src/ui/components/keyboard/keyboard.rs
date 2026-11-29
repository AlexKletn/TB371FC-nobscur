use crate::ui::l10n::Localizer;
use std::{cell::Cell, sync::Arc};

use obscur_kit::{
    OkuiScreen, ScreenData, ScreenError, ScreenRow,
    view::view::{View, ViewValue},
};

const LATIN: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];
const CYRILLIC: [&str; 4] = ["1234567890", "йцукенгшщзхъ", "фывапролджэ", "ячсмитьбюё"];
const SYMBOLS: [&str; 4] = ["!@#$%^&*()", "-_=+[]{}\\|", ";:'\",.<>?", "`~/"];

pub(crate) struct Keyboard {
    screen: OkuiScreen,
    data: ScreenData,
    visible: Cell<bool>,
    shift: Cell<bool>,
    symbols: Cell<bool>,
    cyrillic: Cell<bool>,
}

impl Keyboard {
    pub fn new(l10n: &Localizer) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        data.set("mode", "123");
        data.set("language", "EN");
        data.set("shift_class", "osk-key osk-edge osk-tool");
        for row in ["keys1", "keys2", "keys3", "keys4"] {
            data.set_rows(row, Arc::<[ScreenRow]>::from([]));
        }
        let screen = l10n.compile(include_str!("keyboard.okui"), data.clone())?;
        let keyboard = Self {
            screen,
            data,
            visible: Cell::new(false),
            shift: Cell::new(false),
            symbols: Cell::new(false),
            cyrillic: Cell::new(false),
        };
        keyboard.publish();
        Ok(keyboard)
    }

    pub fn show(&self) {
        self.visible.set(true);
    }
    pub fn hide(&self) {
        self.visible.set(false);
    }
    pub fn view(&self) -> Option<View> {
        self.visible.get().then(|| self.screen.view())
    }

    pub fn toggle_shift(&self) {
        self.shift.set(!self.shift.get());
        self.publish();
    }

    pub fn toggle_symbols(&self) {
        self.symbols.set(!self.symbols.get());
        self.publish();
    }

    pub fn toggle_language(&self) {
        self.cyrillic.set(!self.cyrillic.get());
        self.symbols.set(false);
        self.publish();
    }

    pub fn accept(&self, character: char) {
        if character.is_alphabetic() && self.shift.replace(false) {
            self.publish();
        }
    }

    fn publish(&self) {
        let symbols = self.symbols.get();
        let cyrillic = self.cyrillic.get();
        let rows = match (symbols, cyrillic) {
            (true, _) => SYMBOLS,
            (false, true) => CYRILLIC,
            (false, false) => LATIN,
        };
        self.data.set("mode", if symbols { "ABC" } else { "123" });
        self.data
            .set("language", if cyrillic { "RU" } else { "EN" });
        self.data.set(
            "shift_class",
            if self.shift.get() {
                "osk-key osk-edge osk-tool osk-selected"
            } else {
                "osk-key osk-edge osk-tool"
            },
        );
        for (name, row) in ["keys1", "keys2", "keys3", "keys4"].into_iter().zip(rows) {
            let keys = row
                .chars()
                .map(|character| {
                    let character = if self.shift.get() {
                        character.to_uppercase().next().unwrap_or(character)
                    } else {
                        character
                    };
                    [
                        (
                            "id".into(),
                            ViewValue::from(format!("osk-key-{}", u32::from(character))),
                        ),
                        ("label".into(), ViewValue::from(character.to_string())),
                    ]
                    .into_iter()
                    .collect::<ScreenRow>()
                })
                .collect::<Vec<_>>();
            self.data.set_rows(name, keys);
        }
    }
}
