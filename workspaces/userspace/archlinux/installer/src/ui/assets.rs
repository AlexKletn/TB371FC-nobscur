use std::sync::Arc;

use obscur_kit::{
    AppControl,
    bootstrap::KitBootstrap,
    resource_decode::decoder::ImageDecoder,
    resources::{
        port::{LoadedBytes, ResourceLoader},
        source::ResourceSource,
        state::{ResourceError, ResourceMetadata},
    },
};

struct InstallerAssets;

pub(super) fn install(control: &AppControl) {
    control.with_runtime(|runtime| {
        runtime.set_resource_providers(Arc::new(InstallerAssets), Arc::new(ImageDecoder::new()));
        KitBootstrap::new().install_vector_resources(runtime);
    });
}

impl InstallerAssets {
    fn bytes(source: &ResourceSource) -> Option<&'static [u8]> {
        let ResourceSource::File(path) = source else {
            return None;
        };
        Some(match path.as_ref() {
            "wifi.svg" => include_bytes!("icons/wifi.svg"),
            "refresh.svg" => include_bytes!("icons/refresh.svg"),
            "shift.svg" => include_bytes!("icons/shift.svg"),
            "backspace.svg" => include_bytes!("icons/backspace.svg"),
            "left.svg" => include_bytes!("icons/left.svg"),
            "right.svg" => include_bytes!("icons/right.svg"),
            "gdm.jpg" => include_bytes!("components/environment/previews/gdm.jpg"),
            "sddm.jpg" => include_bytes!("components/environment/previews/sddm.jpg"),
            "gnome.jpg" => include_bytes!("components/environment/previews/gnome.jpg"),
            "plasma.jpg" => include_bytes!("components/environment/previews/plasma.jpg"),
            "nwg-hello.jpg" => include_bytes!("components/environment/previews/nwg-hello.jpg"),
            "hyprland.jpg" => include_bytes!("components/environment/previews/hyprland.jpg"),
            "hyprlogin.jpg" => include_bytes!("components/environment/previews/hyprlogin.jpg"),
            "plasma-mobile.jpg" => {
                include_bytes!("components/environment/previews/plasma-mobile.jpg")
            }
            "phosh.jpg" => include_bytes!("components/environment/previews/phosh.jpg"),
            "lucide/layers.svg" => include_bytes!("icons/lucide/layers.svg"),
            "applications/firefox.png" => include_bytes!("icons/applications/firefox.png"),
            "applications/chromium.png" => include_bytes!("icons/applications/chromium.png"),
            "applications/epiphany.png" => include_bytes!("icons/applications/epiphany.png"),
            "applications/nautilus.png" => include_bytes!("icons/applications/nautilus.png"),
            "applications/loupe.png" => include_bytes!("icons/applications/loupe.png"),
            "applications/papers.png" => include_bytes!("icons/applications/papers.png"),
            "applications/showtime.png" => include_bytes!("icons/applications/showtime.png"),
            "applications/gnome-text-editor.png" => {
                include_bytes!("icons/applications/gnome-text-editor.png")
            }
            "applications/gnome-calculator.png" => {
                include_bytes!("icons/applications/gnome-calculator.png")
            }
            "applications/gnome-calendar.png" => {
                include_bytes!("icons/applications/gnome-calendar.png")
            }
            "applications/gnome-maps.png" => include_bytes!("icons/applications/gnome-maps.png"),
            "applications/angelfish.png" => include_bytes!("icons/applications/angelfish.png"),
            "applications/dolphin.png" => include_bytes!("icons/applications/dolphin.png"),
            "applications/koko.png" => include_bytes!("icons/applications/koko.png"),
            "applications/okular.png" => include_bytes!("icons/applications/okular.png"),
            "applications/kasts.png" => include_bytes!("icons/applications/kasts.png"),
            "applications/kclock.png" => include_bytes!("icons/applications/kclock.png"),
            "applications/kate.png" => include_bytes!("icons/applications/kate.png"),
            "applications/haruna.png" => include_bytes!("icons/applications/haruna.png"),
            "applications/krita.png" => include_bytes!("icons/applications/krita.png"),
            "applications/foliate.png" => include_bytes!("icons/applications/foliate.png"),
            "applications/amberol.png" => include_bytes!("icons/applications/amberol.png"),
            "applications/vlc.png" => include_bytes!("icons/applications/vlc.png"),
            "lucide/circle-plus.svg" => include_bytes!("icons/lucide/circle-plus.svg"),
            "lucide/circle-check.svg" => include_bytes!("icons/lucide/circle-check.svg"),
            "applications/gnome-software.png" => {
                include_bytes!("icons/applications/gnome-software.png")
            }
            "applications/discover.png" => include_bytes!("icons/applications/discover.png"),
            "applications/bazaar.png" => include_bytes!("icons/applications/bazaar.png"),
            "applications/gnome-console.png" => {
                include_bytes!("icons/applications/gnome-console.png")
            }
            "applications/ptyxis.png" => include_bytes!("icons/applications/ptyxis.png"),
            "applications/foot.png" => include_bytes!("icons/applications/foot.png"),
            "applications/konsole.png" => include_bytes!("icons/applications/konsole.png"),
            "lucide/circle.svg" => include_bytes!("icons/lucide/circle.svg"),
            "lucide/grip-vertical.svg" => include_bytes!("icons/lucide/grip-vertical.svg"),
            "lucide/x.svg" => include_bytes!("icons/lucide/x.svg"),
            "gnome-osk.jpg" => {
                include_bytes!("components/onscreen_keyboard/previews/gnome-osk.jpg")
            }
            "plasma-osk.jpg" => {
                include_bytes!("components/onscreen_keyboard/previews/plasma-osk.jpg")
            }
            "squeekboard.jpg" => {
                include_bytes!("components/onscreen_keyboard/previews/squeekboard.jpg")
            }
            "stevia.jpg" => include_bytes!("components/onscreen_keyboard/previews/stevia.jpg"),
            "obscur-keyboard.jpg" => {
                include_bytes!("components/onscreen_keyboard/previews/obscur-keyboard.jpg")
            }
            "wvkbd.jpg" => include_bytes!("components/onscreen_keyboard/previews/wvkbd.jpg"),
            "vboard.jpg" => include_bytes!("components/onscreen_keyboard/previews/vboard.jpg"),
            _ => return None,
        })
    }
}

impl ResourceLoader for InstallerAssets {
    fn can_load(&self, source: &ResourceSource) -> bool {
        Self::bytes(source).is_some()
    }

    fn load(&self, source: &ResourceSource) -> Result<LoadedBytes, ResourceError> {
        let bytes = Self::bytes(source)
            .ok_or_else(|| ResourceError::SourceUnavailable("Unknown installer asset".into()))?;
        let metadata = ResourceMetadata::default().with_byte_size(bytes.len() as u64);
        Ok(LoadedBytes::new(Arc::from(bytes), metadata))
    }
}
