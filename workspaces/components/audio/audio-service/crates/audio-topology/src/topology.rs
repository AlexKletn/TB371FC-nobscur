use std::{fs, io, path::Path};

use serde::Deserialize;

use crate::{Endpoint, PlaybackControls};

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Topology {
    pub card: String,
    pub verb: String,
    pub playback: Option<Endpoint>,
    pub capture: Option<Endpoint>,
    pub playback_controls: Option<PlaybackControls>,
}

impl Topology {
    pub fn load(path: &Path) -> io::Result<Self> {
        Self::parse(&fs::read_to_string(path)?)
    }

    pub fn parse(config: &str) -> io::Result<Self> {
        let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
        let topology: Self = toml::from_str(config)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

        if topology.card.trim().is_empty() || topology.verb.trim().is_empty() {
            return Err(invalid("audio topology requires an ALSA card and UCM verb"));
        }
        if topology.playback.is_none() && topology.capture.is_none() {
            return Err(invalid("audio topology requires at least one endpoint"));
        }
        for endpoint in topology.playback.iter().chain(topology.capture.iter()) {
            if endpoint.device.trim().is_empty() {
                return Err(invalid("audio endpoint requires a UCM device name"));
            }
        }
        if let Some(controls) = &topology.playback_controls {
            if topology.playback.is_none() {
                return Err(invalid("playback controls require a playback endpoint"));
            }
            for control in controls.volume.iter().chain(controls.switch.iter()) {
                if control.trim().is_empty() {
                    return Err(invalid("playback control name must be nonempty"));
                }
            }
        }
        Ok(topology)
    }
}

#[cfg(test)]
#[path = "topology.tests.rs"]
mod tests;
