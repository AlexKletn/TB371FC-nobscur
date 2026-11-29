pub(super) struct KeyboardOption {
    pub id: &'static str,
    pub name: &'static str,
    pub platform: &'static str,
    pub description: &'static str,
    pub preview: &'static str,
}

impl KeyboardOption {
    pub const ALL: &[Self] = &[
        Self {
            id: "auto",
            name: "@keyboard-auto",
            platform: "@keyboard-automatic",
            description: "keyboard-auto-description",
            preview: "",
        },
        Self {
            id: "gnome",
            name: "GNOME Shell",
            platform: "GNOME",
            description: "keyboard-gnome-description",
            preview: "gnome-osk.jpg",
        },
        Self {
            id: "plasma",
            name: "Plasma Keyboard",
            platform: "@keyboard-plasma-platform",
            description: "keyboard-plasma-description",
            preview: "plasma-osk.jpg",
        },
        Self {
            id: "squeekboard",
            name: "Squeekboard",
            platform: "Phosh",
            description: "keyboard-squeekboard-description",
            preview: "squeekboard.jpg",
        },
        Self {
            id: "stevia",
            name: "Stevia",
            platform: "Phosh",
            description: "keyboard-stevia-description",
            preview: "stevia.jpg",
        },
        Self {
            id: "obscur-keyboard",
            name: "obscur.virtual-keyboard",
            platform: "Hyprland",
            description: "keyboard-obscur-keyboard-description",
            preview: "obscur-keyboard.jpg",
        },
        Self {
            id: "wvkbd",
            name: "wvkbd",
            platform: "@keyboard-wvkbd-platform",
            description: "keyboard-wvkbd-description",
            preview: "wvkbd.jpg",
        },
        Self {
            id: "vboard",
            name: "Vboard",
            platform: "KDE Plasma · AUR",
            description: "keyboard-vboard-description",
            preview: "vboard.jpg",
        },
    ];
}
