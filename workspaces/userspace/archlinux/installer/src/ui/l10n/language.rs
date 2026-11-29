#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(crate) enum Language {
    #[default]
    Russian,
    English,
}

impl Language {
    pub(crate) fn tag(self) -> &'static str {
        match self {
            Self::Russian => "ru",
            Self::English => "en",
        }
    }

    pub(crate) fn system_locale(self) -> &'static str {
        match self {
            Self::Russian => "ru_RU.UTF-8",
            Self::English => "en_US.UTF-8",
        }
    }
}
