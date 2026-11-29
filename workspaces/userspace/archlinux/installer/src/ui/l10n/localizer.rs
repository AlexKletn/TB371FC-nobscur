use std::cell::{Cell, RefCell};

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use obscur_kit::{OkuiScreen, ScreenData, ScreenError};

use super::Language;

const RUSSIAN: &str = include_str!("../../../locales/ru.ftl");
const ENGLISH: &str = include_str!("../../../locales/en.ftl");

pub(crate) struct Localizer {
    language: Cell<Language>,
    russian: FluentBundle<FluentResource>,
    english: FluentBundle<FluentResource>,
    screens: RefCell<Vec<(ScreenData, Vec<&'static str>)>>,
}

impl Default for Localizer {
    fn default() -> Self {
        Self {
            language: Cell::default(),
            russian: bundle(Language::Russian, RUSSIAN),
            english: bundle(Language::English, ENGLISH),
            screens: RefCell::default(),
        }
    }
}

impl Localizer {
    pub(crate) fn language(&self) -> Language {
        self.language.get()
    }

    pub(crate) fn set_language(&self, language: Language) {
        if self.language.replace(language) == language {
            return;
        }
        for (data, keys) in self.screens.borrow().iter() {
            self.publish(data, keys);
        }
    }

    pub(crate) fn compile(
        &self,
        source: &'static str,
        data: ScreenData,
    ) -> Result<OkuiScreen, ScreenError> {
        let keys: Vec<_> = source
            .split("{l10n_")
            .skip(1)
            .filter_map(|binding| binding.split_once('}').map(|(key, _)| key))
            .collect();
        self.publish(&data, &keys);
        let screen = OkuiScreen::compile_with(source, data.clone())?;
        self.screens.borrow_mut().push((data, keys));
        Ok(screen)
    }

    pub(crate) fn text(&self, key: &str) -> String {
        self.format(key, None)
    }

    pub(crate) fn with_value(&self, key: &str, value: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("value", value);
        self.format(key, Some(&args))
    }

    fn publish(&self, data: &ScreenData, keys: &[&str]) {
        for key in keys {
            data.set(&format!("l10n_{key}"), self.text(&key.replace('_', "-")));
        }
        for language in [Language::Russian, Language::English] {
            let active = self.language.get() == language;
            let tag = language.tag();
            data.set(&format!("language_{tag}"), active);
            data.set(
                &format!("language_{tag}_class"),
                if active {
                    "setup-secondary welcome-language-selected"
                } else {
                    "setup-secondary"
                },
            );
        }
    }

    fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> String {
        let preferred = match self.language.get() {
            Language::Russian => &self.russian,
            Language::English => &self.english,
        };
        [preferred, &self.english]
            .into_iter()
            .find_map(|bundle| {
                let pattern = bundle.get_message(key)?.value()?;
                let mut errors = Vec::new();
                let text = bundle.format_pattern(pattern, args, &mut errors);
                errors.is_empty().then(|| text.into_owned())
            })
            .unwrap_or_else(|| key.into())
    }
}

fn bundle(language: Language, source: &str) -> FluentBundle<FluentResource> {
    let resource =
        FluentResource::try_new(source.to_owned()).expect("valid installer translations");
    let mut bundle = FluentBundle::new(vec![language.tag().parse().expect("valid language tag")]);
    bundle.set_use_isolating(false);
    bundle
        .add_resource(resource)
        .expect("unique installer translation keys");
    bundle
}
