use std::{fs, io, path::Path};

pub(crate) struct AudioTarget {
    pub(crate) alsa_card: Option<String>,
    pub(crate) alsa_control: Option<String>,
    pub(crate) pipewire_node: String,
}

impl AudioTarget {
    pub(crate) fn load(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };
        Self::parse(&text)
    }

    fn parse(text: &str) -> io::Result<Self> {
        let mut target = Self {
            alsa_card: None,
            alsa_control: None,
            pipewire_node: "sonare".into(),
        };
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let invalid = || {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("audio target line {}", index + 1),
                )
            };
            let (key, value) = line.split_once('=').ok_or_else(invalid)?;
            let value = value.trim();
            if value.is_empty() {
                return Err(invalid());
            }
            match key.trim() {
                "alsa_card" => target.alsa_card = Some(value.into()),
                "alsa_control" => target.alsa_control = Some(value.into()),
                "pipewire_node" => target.pipewire_node = value.into(),
                _ => return Err(invalid()),
            }
        }
        if target.alsa_card.is_some() != target.alsa_control.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "alsa_card and alsa_control must be configured together",
            ));
        }
        Ok(target)
    }
}

#[cfg(test)]
#[path = "audio_target.tests.rs"]
mod tests;
