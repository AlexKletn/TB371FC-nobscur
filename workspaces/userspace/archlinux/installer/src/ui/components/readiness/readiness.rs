use crate::ui::l10n::Localizer;
use obscur_kit::{OkuiScreen, ScreenData, ScreenError};

use crate::device::DeviceStatus;
use crate::usb_power::UsbPower;
use obscur_kit::view::view::{SLOT, View, ViewFragment, ViewProperty, project_slots};

use super::super::{battery::Battery, network::Network};

pub(crate) struct Readiness {
    screen: OkuiScreen,
    ssh: OkuiScreen,
    battery: Battery,
    network: Network,
    data: ScreenData,
}

impl Readiness {
    pub fn new(l10n: &Localizer, status: DeviceStatus) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        data.set("install_confirmation", false);
        data.set("install_message", "");
        data.set("display_manager", "");
        data.set("desktops", "");
        data.set("applications_count", "0");
        data.set("onscreen_keyboard", "");
        data.set("time_zone", "");
        data.set("storage_summary", "");
        data.set("username", "");
        data.set("hostname", "");
        data.set("system_locale", "");
        data.set("extra_locales", "");
        data.set("has_extra_locales", false);
        let screen = l10n.compile(include_str!("readiness.okui"), data.clone())?;
        let ssh = l10n.compile(include_str!("ssh.okui"), data.clone())?;
        let battery = Battery::new(l10n, &status.power)?;
        let network = Network::new(l10n, status.wifi)?;
        let readiness = Self {
            screen,
            ssh,
            battery,
            network,
            data,
        };
        readiness.refresh(l10n, status);
        Ok(readiness)
    }

    pub fn view(&self, overlay: Option<View>) -> View {
        self.with_indicators(self.screen.view(), overlay)
    }

    pub fn with_indicators(&self, screen: View, overlay: Option<View>) -> View {
        self.with_keyboard(screen, overlay, None)
    }

    pub fn with_keyboard(
        &self,
        screen: View,
        overlay: Option<View>,
        keyboard: Option<View>,
    ) -> View {
        let nodes = [
            ("network", self.network.view()),
            ("battery", self.battery.view()),
            ("ssh", self.ssh.view()),
        ]
        .into_iter()
        .chain(overlay.map(|view| ("wifi-overlay", view)))
        .chain(keyboard.map(|view| ("keyboard", view)))
        .flat_map(|(name, widget)| {
            widget
                .into_fragment()
                .into_nodes()
                .into_iter()
                .map(move |node| node.with_prop(ViewProperty::new(SLOT, name.into())))
        })
        .collect();
        project_slots(screen, &ViewFragment::from_nodes(nodes))
    }

    pub fn confirm_install(&self, show: bool) {
        self.data.set("install_confirmation", show);
        self.data.set("install_message", "");
    }

    pub fn install_message(&self, message: String) {
        self.data.set("install_confirmation", false);
        self.data.set("install_message", message);
    }

    pub fn set_environment(&self, (manager, desktops): (String, String)) {
        self.data.set("display_manager", manager);
        self.data.set("desktops", desktops);
    }

    pub fn set_onscreen_keyboard(&self, keyboard: String) {
        self.data.set("onscreen_keyboard", keyboard);
    }

    pub fn set_packages(&self, count: usize) {
        self.data.set("applications_count", count.to_string());
    }

    pub fn set_account(&self, username: String, hostname: String) {
        self.data.set("username", username);
        self.data.set("hostname", hostname);
    }

    pub fn set_storage(&self, summary: String) {
        self.data.set("storage_summary", summary);
    }

    pub fn set_regional(&self, (zone, locale, extra): (String, String, Vec<String>)) {
        self.data.set("time_zone", zone);
        self.data.set("system_locale", locale);
        self.data.set("has_extra_locales", !extra.is_empty());
        self.data.set("extra_locales", extra.join(", "));
    }

    pub fn refresh(&self, l10n: &Localizer, status: DeviceStatus) {
        self.data.set("battery", l10n.text(status.power.battery));
        self.battery.refresh(l10n, &status.power);
        self.data.set("usb", usb_label(l10n, status.power.usb));
        self.network
            .refresh(l10n, status.wifi, status.wifi_name.as_deref());
        self.data.set("wifi", l10n.text(status.wifi.message_key()));
        self.data.set(
            "ssh_address",
            status
                .ssh
                .address
                .map_or_else(|| l10n.text("ssh-waiting"), |ip| format!("SSH · root@{ip}")),
        );
        self.data.set(
            "ssh_password",
            status.ssh.password.map_or_else(
                || l10n.text("ssh-no-password"),
                |password| l10n.with_value("ssh-password", &password),
            ),
        );
    }
}

fn usb_label(l10n: &Localizer, power: UsbPower) -> String {
    match power {
        UsbPower::Unknown => l10n.text("power-no-data"),
        UsbPower::Disconnected => l10n.text("power-disconnected"),
        UsbPower::Connected {
            mode,
            voltage_volts,
        } => {
            let mode = mode.unwrap_or_else(|| l10n.text("power-connected"));
            match voltage_volts {
                Some(voltage) => format!(
                    "{mode} · {}",
                    l10n.with_value("power-volts", &format!("{voltage:.2}"))
                ),
                None => mode,
            }
        }
    }
}
