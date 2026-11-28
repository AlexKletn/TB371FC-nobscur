// SPDX-License-Identifier: GPL-2.0-only

use kernel::error::{code::EINVAL, Error, Result};

use crate::playback_bridge::{playback_error, PlaybackContext};

const VOLUME: u32 = 0;
const SWITCH: u32 = 1;
const SLOT: u32 = 2;

#[no_mangle]
extern "C" fn tfa9894_control_get(context: &PlaybackContext, control: u32) -> i32 {
    let read = || -> Result<i32> {
        let mut amplifier = context.amplifier()?;
        match control {
            VOLUME => amplifier.speaker_volume().map(i32::from),
            SWITCH => amplifier.speaker_enabled().map(i32::from),
            SLOT => amplifier.receive_slot().map(i32::from),
            _ => Err(EINVAL),
        }
    };
    read().unwrap_or_else(Error::to_errno)
}

#[no_mangle]
extern "C" fn tfa9894_control_set(context: &PlaybackContext, control: u32, value: i32) -> i32 {
    let write = || -> Result<bool> {
        let mut amplifier = context.amplifier()?;
        match (control, value) {
            (VOLUME, 0..=255) => amplifier
                .set_speaker_volume(value as u8)
                .map_err(playback_error),
            (SWITCH, 0..=1) => amplifier
                .set_speaker_enabled(value != 0)
                .map_err(playback_error),
            (SLOT, 0..=3) => {
                let slot = value as u8;
                if amplifier.receive_slot()? == slot {
                    return Ok(false);
                }
                amplifier.set_receive_slot(slot).map_err(playback_error)?;
                Ok(true)
            }
            _ => Err(EINVAL),
        }
    };
    write().map_or_else(Error::to_errno, i32::from)
}
