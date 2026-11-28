use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlaybackControls {
    pub volume: Option<String>,
    pub switch: Option<String>,
}
