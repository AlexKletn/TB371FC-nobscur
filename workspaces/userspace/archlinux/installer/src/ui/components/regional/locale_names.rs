use icu_experimental::displaynames::LocaleDisplayNamesFormatter;
use icu_locale_core::Locale;

use crate::ui::l10n::Language;

pub(super) struct LocaleNames(LocaleDisplayNamesFormatter);

impl LocaleNames {
    pub(super) fn new(language: Language) -> Self {
        let locale: Locale = language
            .tag()
            .parse()
            .expect("supported installer language");
        Self(
            LocaleDisplayNamesFormatter::try_new(locale.into(), Default::default())
                .expect("compiled display names for installer language"),
        )
    }

    pub(super) fn label(&self, id: &str) -> String {
        let base = id.split(['.', '@']).next().unwrap_or(id);
        let Ok(locale) = base.replace('_', "-").parse::<Locale>() else {
            return id.into();
        };
        let name = self.0.of(&locale);
        match id.split_once('@') {
            Some((_, modifier)) => format!("{name} · {modifier}"),
            None => name.into_owned(),
        }
    }
}
