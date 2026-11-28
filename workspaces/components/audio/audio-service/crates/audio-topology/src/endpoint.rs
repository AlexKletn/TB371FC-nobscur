use std::num::NonZeroU16;

use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub device: String,
    pub pcm: u32,
    pub channels: NonZeroU16,
}
