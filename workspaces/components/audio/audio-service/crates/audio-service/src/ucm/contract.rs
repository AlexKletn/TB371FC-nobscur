use std::{ffi::CString, io};

use audio_topology::{Endpoint, Topology};

use super::Session;
use crate::mixer::Device;

impl Session {
    pub(super) fn validate(&self, topology: &Topology) -> io::Result<()> {
        if let Some(endpoint) = &topology.playback {
            self.validate_endpoint(topology, endpoint, "Playback")?;
            if let Some(controls) = &topology.playback_controls {
                let controls = [
                    ("PlaybackVolume", controls.volume.as_deref()),
                    ("PlaybackSwitch", controls.switch.as_deref()),
                ];
                if controls.iter().any(|(_, control)| control.is_some()) {
                    let name = match self.endpoint_value(topology, endpoint, "PlaybackCTL") {
                        Ok(name) => name,
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {
                            format!("hw:{}", topology.card)
                        }
                        Err(error) => return Err(error),
                    };
                    let mut mixer = Device::open(&name)?;
                    for (key, expected) in controls {
                        if let Some(expected) = expected {
                            let actual = self.endpoint_value(topology, endpoint, key)?;
                            require_match(key, &actual, expected)?;
                            mixer.require_control(expected)?;
                        }
                    }
                }
            }
        }
        if let Some(endpoint) = &topology.capture {
            self.validate_endpoint(topology, endpoint, "Capture")?;
        }
        Ok(())
    }

    fn validate_endpoint(
        &self,
        topology: &Topology,
        endpoint: &Endpoint,
        direction: &str,
    ) -> io::Result<()> {
        let pcm_key = format!("{direction}PCM");
        let pcm = self.endpoint_value(topology, endpoint, &pcm_key)?;
        let expected_pcm = format!("hw:{},{}", topology.card, endpoint.pcm);
        require_match(&pcm_key, unprefixed_pcm(&pcm), &expected_pcm)?;

        let channels_key = format!("{direction}Channels");
        let channels = self.endpoint_value(topology, endpoint, &channels_key)?;
        require_match(&channels_key, &channels, &endpoint.channels.to_string())
    }

    fn endpoint_value(
        &self,
        topology: &Topology,
        endpoint: &Endpoint,
        key: &str,
    ) -> io::Result<String> {
        let identifier = CString::new(format!("={key}/{}/{}", endpoint.device, topology.verb))?;
        self.get(&identifier)
    }
}

fn unprefixed_pcm(pcm: &str) -> &str {
    match pcm
        .strip_prefix("_ucm")
        .and_then(|value| value.split_once('.'))
    {
        Some((instance, name))
            if !instance.is_empty() && instance.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            name
        }
        _ => pcm,
    }
}

fn require_match(key: &str, actual: &str, expected: &str) -> io::Result<()> {
    if actual == expected {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        format!("UCM {key} is {actual:?}, expected {expected:?}"),
    ))
}

#[cfg(test)]
#[path = "contract.tests.rs"]
mod tests;
