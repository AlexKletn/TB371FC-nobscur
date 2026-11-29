use crate::ui::l10n::Localizer;
use obscur_kit::{OkuiScreen, ScreenData, ScreenError, view::view::View};

use crate::wifi_status::WifiStatus;

pub(crate) struct Network {
    screen: OkuiScreen,
    data: ScreenData,
}

impl Network {
    pub fn new(l10n: &Localizer, wifi: WifiStatus) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        Self::set_status(l10n, &data, wifi, None);
        let screen = l10n.compile(include_str!("network.okui"), data.clone())?;
        Ok(Self { screen, data })
    }

    pub fn refresh(&self, l10n: &Localizer, wifi: WifiStatus, name: Option<&str>) {
        Self::set_status(l10n, &self.data, wifi, name);
    }

    pub fn view(&self) -> View {
        self.screen.view()
    }

    fn set_status(l10n: &Localizer, data: &ScreenData, wifi: WifiStatus, name: Option<&str>) {
        let indicator = if matches!(wifi, WifiStatus::Connected) {
            "setup-icon"
        } else {
            "setup-icon icon-muted"
        };
        let name = name.filter(|_| matches!(wifi, WifiStatus::Connected));
        let label = name.map_or_else(
            || l10n.with_value("wifi-settings", &l10n.text(wifi.message_key())),
            |name| l10n.with_value("wifi-settings-network", name),
        );
        data.set("network_label", label);
        data.set("network_name", name.unwrap_or("Wi-Fi"));
        data.set("network_icon", indicator);
    }
}
