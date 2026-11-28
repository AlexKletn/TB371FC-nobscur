// SPDX-License-Identifier: GPL-2.0-only

use core::{
    ffi::{c_char, c_void, CStr},
    ptr::NonNull,
    slice,
};
use kernel::error::{
    code::{EINVAL, EIO, ENODEV, ETIMEDOUT},
    Error, Result,
};

use crate::{
    container::{Container, ProfileSelection},
    dsp::DspError,
    i2c_bus::I2cBus,
    linux_delay::LinuxDelay,
    InitializationError, PlaybackError, ProbeError, ProfileError, Tfa9894,
};

#[repr(C)]
pub(crate) struct PlaybackContext {
    client: *mut c_void,
    firmware: *const u8,
    firmware_size: usize,
    profile: *const c_char,
    address: u8,
}

impl PlaybackContext {
    pub(crate) fn amplifier(&self) -> Result<Tfa9894<I2cBus<'_>>> {
        let client = NonNull::new(self.client).ok_or(EINVAL)?;
        // SAFETY: The bound client outlives this callback and every transfer.
        Tfa9894::probe(unsafe { I2cBus::new(client) }).map_err(|error| match error {
            ProbeError::Bus(source) => source,
            ProbeError::UnsupportedRevision(_) => ENODEV,
        })
    }

    fn profile(&self) -> Result<ProfileSelection<'_>> {
        // SAFETY: The bridge retains the firmware buffer and the terminated profile name.
        let firmware = unsafe { slice::from_raw_parts(self.firmware, self.firmware_size) };
        // SAFETY: The profile points to a device property or a static C string.
        let profile = unsafe { CStr::from_ptr(self.profile) };
        Container::parse(firmware)
            .and_then(|image| image.select(self.address, profile.to_bytes()))
            .map_err(|_| EINVAL)
    }
}

#[no_mangle]
extern "C" fn tfa9894_prepare(context: &PlaybackContext) -> i32 {
    run(|| {
        let profile = context.profile()?;
        let mut amplifier = context.amplifier()?;
        amplifier.initialize().map_err(|error| match error {
            InitializationError::RegisterAccess { source, .. } => source,
            InitializationError::UnsupportedRevision(_) => ENODEV,
        })?;
        amplifier
            .apply_profile(&profile)
            .map_err(|error| match error {
                ProfileError::RegisterAccess { source, .. } => source,
                ProfileError::Container(_) => EINVAL,
            })?;
        amplifier.configure_playback().map_err(playback_error)
    })
}

#[no_mangle]
extern "C" fn tfa9894_set_mute(
    context: &PlaybackContext,
    mute: i32,
    slot: i32,
    playback_started: bool,
) -> i32 {
    run(|| {
        let mut amplifier = context.amplifier()?;
        if mute != 0 {
            return amplifier.mute().map_err(playback_error);
        }
        let slot = match slot {
            -1 => None,
            0..=3 => Some(slot as u8),
            _ => return Err(EINVAL),
        };
        if playback_started
            && amplifier
                .resume_playback(slot, &mut LinuxDelay)
                .map_err(playback_error)?
        {
            return Ok(());
        }
        amplifier
            .start_playback(&context.profile()?, slot, &mut LinuxDelay)
            .map_err(playback_error)
    })
}

pub(crate) fn playback_error(error: PlaybackError<Error>) -> Error {
    match error {
        PlaybackError::Bus(source) | PlaybackError::Dsp(DspError::Bus(source)) => source,
        PlaybackError::ClockTimeout
        | PlaybackError::Dsp(DspError::AcknowledgeTimeout | DspError::ResponseTimeout) => ETIMEDOUT,
        PlaybackError::Dsp(DspError::Rejected(_)) => EIO,
        PlaybackError::Dsp(_) | PlaybackError::InvalidSlot => EINVAL,
    }
}

fn run(operation: impl FnOnce() -> Result) -> i32 {
    operation().map_or_else(Error::to_errno, |()| 0)
}
