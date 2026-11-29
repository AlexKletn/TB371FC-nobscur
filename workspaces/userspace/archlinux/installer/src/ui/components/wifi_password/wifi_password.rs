use crate::ui::l10n::Localizer;
use std::cell::RefCell;

use obscur_kit::{
    OkuiScreen, ScreenData, ScreenError,
    view::view::{SLOT, View, ViewFragment, ViewProperty, project_slots},
};
use zeroize::Zeroizing;

use crate::wifi::AccessPoint;

use super::super::keyboard::Keyboard;

#[cfg(test)]
#[path = "wifi_password.tests.rs"]
mod tests;

pub(crate) struct WifiPassword {
    screen: OkuiScreen,
    data: ScreenData,
    network: RefCell<Option<AccessPoint>>,
    password: RefCell<Zeroizing<String>>,
    pub keyboard: Keyboard,
}

impl WifiPassword {
    pub fn new(l10n: &Localizer) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        data.set("network_name", "");
        data.set("password", "");
        data.set("invalid", true);
        let screen = l10n.compile(include_str!("wifi_password.okui"), data.clone())?;
        Ok(Self {
            screen,
            data,
            network: RefCell::new(None),
            password: RefCell::default(),
            keyboard: Keyboard::new(l10n)?,
        })
    }

    pub fn open(&self, network: AccessPoint) {
        self.cancel();
        self.data.set("network_name", network.name.as_str());
        self.network.replace(Some(network));
    }

    pub fn is_open(&self) -> bool {
        self.network.borrow().is_some()
    }

    pub fn view(&self) -> Option<View> {
        if !self.is_open() {
            return None;
        }
        let nodes = self
            .keyboard
            .view()
            .into_iter()
            .flat_map(|view| view.into_fragment().into_nodes())
            .map(|node| node.with_prop(ViewProperty::new(SLOT, "keyboard".into())))
            .collect();
        Some(project_slots(
            self.screen.view(),
            &ViewFragment::from_nodes(nodes),
        ))
    }

    pub fn cancel(&self) {
        self.network.take();
        self.reset();
    }

    pub fn edit(&self, value: &str) {
        if self.is_open() {
            self.password.replace(Zeroizing::new(value.to_owned()));
            self.data.set("password", value);
            self.data.set("invalid", !valid_password(value));
        }
    }

    pub fn take(&self) -> Option<(AccessPoint, Zeroizing<String>)> {
        if !valid_password(&self.password.borrow()) {
            return None;
        }
        let network = self.network.take()?;
        let password = self.password.take();
        self.reset();
        Some((network, password))
    }

    fn reset(&self) {
        self.password.take();
        self.keyboard.hide();
        self.data.set("password", "");
        self.data.set("invalid", true);
    }
}

fn valid_password(value: &str) -> bool {
    (8..=63).contains(&value.len()) && !value.chars().any(char::is_control)
}
