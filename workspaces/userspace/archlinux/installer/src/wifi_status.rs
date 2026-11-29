use std::fs;
use std::path::Path;

#[derive(Clone, Copy)]
pub(crate) enum WifiStatus {
    Connected,
    Disconnected,
    NoAdapter,
    Unknown,
}

impl WifiStatus {
    pub fn read(devices: &Path) -> Self {
        let Ok(interfaces) = fs::read_dir(devices) else {
            return Self::Unknown;
        };
        let mut detected = false;
        for interface in interfaces.flatten().map(|interface| interface.path()) {
            if !interface.join("phy80211").exists() && !interface.join("wireless").exists() {
                continue;
            }
            detected = true;
            if fs::read_to_string(interface.join("carrier")).is_ok_and(|value| value.trim() == "1")
            {
                return Self::Connected;
            }
        }
        if detected {
            Self::Disconnected
        } else {
            Self::NoAdapter
        }
    }

    pub fn message_key(self) -> &'static str {
        match self {
            Self::Connected => "wifi-status-connected",
            Self::Disconnected => "wifi-status-offline",
            Self::NoAdapter => "wifi-status-no-adapter",
            Self::Unknown => "wifi-status-unknown",
        }
    }
}
