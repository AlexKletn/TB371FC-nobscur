use crate::ui::l10n::Localizer;
use obscur_kit::{OkuiScreen, ScreenData, ScreenError, view::view::View};

use crate::power_supply::PowerStatus;

pub(crate) struct Battery {
    screen: OkuiScreen,
    data: ScreenData,
}

impl Battery {
    pub fn new(l10n: &Localizer, power: &PowerStatus) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        Self::set_readings(l10n, &data, power);
        let screen = l10n.compile(include_str!("battery.okui"), data.clone())?;
        Ok(Self { screen, data })
    }

    pub fn refresh(&self, l10n: &Localizer, power: &PowerStatus) {
        Self::set_readings(l10n, &self.data, power);
    }

    pub fn view(&self) -> View {
        self.screen.view()
    }

    fn set_readings(l10n: &Localizer, data: &ScreenData, power: &PowerStatus) {
        let percentage = power
            .capacity
            .map_or_else(|| "—".into(), |value| format!("{value}%"));
        data.set("percentage", percentage);
        data.set(
            "fill_style",
            format!("width: {}%;", power.capacity.unwrap_or_default()),
        );
        data.set(
            "current",
            power.current_amps.map_or_else(
                || l10n.text("power-no-data"),
                |current| l10n.with_value("power-amps", &format!("{current:+.2}")),
            ),
        );
    }
}
