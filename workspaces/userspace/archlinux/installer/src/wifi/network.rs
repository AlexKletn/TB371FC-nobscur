#[derive(Clone)]
pub(crate) struct AccessPoint {
    pub id: String,
    pub name: String,
    pub security: String,
    pub connected: bool,
    pub known: bool,
    pub signal_mbm: i16,
}

impl AccessPoint {
    pub fn demo() -> Vec<Self> {
        [
            ("Home Wi-Fi", "psk"),
            ("Guest", "open"),
            ("Tablet Lab", "psk"),
            ("Office 5 GHz", "psk"),
            ("Workshop", "psk"),
            ("Library Guest", "open"),
            ("Studio", "psk"),
            ("Coffee Corner", "open"),
            ("Lenovo Hotspot", "psk"),
            ("Conference", "8021x"),
            ("Upstairs", "psk"),
            ("Courtyard", "open"),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (name, security))| Self {
            id: name.into(),
            name: name.into(),
            security: security.into(),
            connected: false,
            known: name == "Tablet Lab",
            signal_mbm: -4500 - index as i16 * 320,
        })
        .collect()
    }
}
