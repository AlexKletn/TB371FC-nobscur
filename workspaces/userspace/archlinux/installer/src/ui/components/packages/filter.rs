#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    All,
    Gnome,
    Kde,
    Other,
    Selected,
}

impl Filter {
    pub const OPTIONS: [(Self, &str); 5] = [
        (Self::All, "all"),
        (Self::Gnome, "gnome"),
        (Self::Kde, "kde"),
        (Self::Other, "other"),
        (Self::Selected, "selected"),
    ];

    pub fn matches(self, group: Self, selected: bool) -> bool {
        match self {
            Self::All => true,
            Self::Selected => selected,
            _ => self == group,
        }
    }
}
