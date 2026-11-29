use obscur_kit::{OkuiScreen, ScreenData, ScreenError};

use crate::ui::l10n::Localizer;

pub(crate) fn screen(l10n: &Localizer) -> Result<OkuiScreen, ScreenError> {
    l10n.compile(include_str!("welcome.okui"), ScreenData::new())
}
