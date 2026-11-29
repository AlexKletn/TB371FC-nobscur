use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use obscur_kit::{
    App, OkuiScreen, ScreenData, ScreenError, identity::InternedSymbol, view::view::View,
};
use zeroize::Zeroizing;

use crate::ui::l10n::Localizer;

pub(crate) struct Account {
    screen: OkuiScreen,
    data: ScreenData,
    username: RefCell<String>,
    hostname: RefCell<String>,
    device_step: Cell<bool>,
    password: RefCell<Zeroizing<String>>,
}

impl Account {
    pub fn new(l10n: &Localizer) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        data.set("device_step", false);
        data.set("username", "");
        data.set("hostname", "tb371fc");
        data.set("account_password", "");
        data.set("valid_username", false);
        data.set("invalid_hostname", false);
        data.set("invalid_account", true);
        let screen = l10n.compile(include_str!("account.okui"), data.clone())?;
        Ok(Self {
            screen,
            data,
            username: RefCell::default(),
            hostname: RefCell::new("tb371fc".into()),
            device_step: Cell::default(),
            password: RefCell::default(),
        })
    }

    pub fn view(&self, device_step: bool) -> View {
        if self.device_step.replace(device_step) != device_step {
            self.data.set("device_step", device_step);
        }
        self.screen.view()
    }

    pub fn bind(self: &Rc<Self>, app: App) -> App {
        let account = Rc::clone(self);
        app.control().with_runtime(move |runtime| {
            for field in ["username", "hostname", "account_password"] {
                let account = Rc::clone(&account);
                runtime.on_text_input(InternedSymbol::named(field), move |value| {
                    account.edit(field, value);
                });
            }
        });
        app
    }

    pub fn has_username(&self) -> bool {
        valid_username(&self.username.borrow())
    }

    pub fn with_password<T>(&self, use_password: impl FnOnce(&str) -> T) -> T {
        use_password(&self.password.borrow())
    }

    pub fn summary(&self) -> Option<(String, String)> {
        let username = self.username.borrow();
        let hostname = self.hostname.borrow();
        (valid_username(&username) && valid_hostname(&hostname))
            .then(|| (username.clone(), hostname.clone()))
    }

    fn edit(&self, field: &str, value: &str) {
        match field {
            "username" => {
                self.username.replace(value.to_owned());
                self.data.set("valid_username", valid_username(value));
            }
            "hostname" => {
                self.hostname.replace(value.to_owned());
                self.data.set("invalid_hostname", !valid_hostname(value));
            }
            "account_password" => {
                self.password.replace(Zeroizing::new(value.to_owned()));
            }
            _ => return,
        }
        self.data.set(field, value);
        self.data.set("invalid_account", !self.has_username());
    }
}

fn valid_username(name: &str) -> bool {
    name.len() <= 32
        && name != "root"
        && name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

fn valid_hostname(name: &str) -> bool {
    name.len() <= 63
        && name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
        && name
            .bytes()
            .last()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[cfg(test)]
#[path = "account.tests.rs"]
mod tests;
