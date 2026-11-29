use super::filter::Filter::{self, Gnome, Kde, Other};

pub(super) const BASE: &str = include_str!("../../../../../packages/base.txt");
pub(super) const GRAPHICS: &str = include_str!("../../../../../packages/graphics.txt");

pub(super) const APPLICATIONS: &[(&str, &str, &str, Filter)] = &[
    ("firefox", "Firefox", "app-browser", Other),
    ("chromium", "Chromium", "app-browser", Other),
    ("epiphany", "GNOME Web", "app-browser", Gnome),
    ("gnome-software", "GNOME Software", "app-gnome-store", Gnome),
    (
        "gnome-console",
        "GNOME Console",
        "app-gnome-terminal",
        Gnome,
    ),
    ("ptyxis", "Ptyxis", "app-profile-terminal", Gnome),
    ("nautilus", "Nautilus", "app-file-manager", Gnome),
    ("loupe", "Loupe", "app-photo-viewer", Gnome),
    ("papers", "Papers", "app-pdf-reader", Gnome),
    ("showtime", "Showtime", "app-video-player", Gnome),
    ("gnome-text-editor", "GNOME Text Editor", "app-notes", Gnome),
    (
        "gnome-calculator",
        "GNOME Calculator",
        "app-calculator",
        Gnome,
    ),
    ("gnome-calendar", "GNOME Calendar", "app-calendar", Gnome),
    ("gnome-maps", "GNOME Maps", "app-maps", Gnome),
    ("angelfish", "Angelfish", "app-touch-browser", Kde),
    ("discover", "KDE Discover", "app-kde-store", Kde),
    ("konsole", "Konsole", "app-kde-terminal", Kde),
    ("dolphin", "Dolphin", "app-file-manager", Kde),
    ("koko", "Koko", "app-albums", Kde),
    ("okular", "Okular", "app-documents", Kde),
    ("haruna", "Haruna", "app-video-player", Kde),
    ("kate", "Kate", "app-editor", Kde),
    ("kasts", "Kasts", "app-podcasts", Kde),
    ("kclock", "KClock", "app-clock", Kde),
    ("krita", "Krita", "app-drawing", Kde),
    ("bazaar", "Bazaar", "app-flathub", Other),
    ("foot", "Foot", "app-wayland-terminal", Other),
    ("foliate", "Foliate", "app-ebooks", Other),
    ("amberol", "Amberol", "app-music", Other),
    ("vlc", "VLC", "app-media", Other),
];
