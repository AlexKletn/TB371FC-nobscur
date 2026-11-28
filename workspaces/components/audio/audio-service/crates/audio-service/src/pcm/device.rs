use std::{
    ffi::{CStr, CString, c_void},
    io,
    ptr::{self, NonNull},
};

use audio_topology::{Endpoint, Topology};

use super::{
    bindings::{
        snd_pcm_close, snd_pcm_hw_params_any, snd_pcm_hw_params_test_channels, snd_pcm_open,
    },
    parameters::Parameters,
};

const PLAYBACK: i32 = 0;
const CAPTURE: i32 = 1;
const NONBLOCK: i32 = 1;

pub(crate) struct Device(NonNull<c_void>);

impl Device {
    pub(crate) fn check_topology(topology: &Topology) -> io::Result<()> {
        for (direction, endpoint) in [(PLAYBACK, &topology.playback), (CAPTURE, &topology.capture)]
        {
            if let Some(endpoint) = endpoint {
                Self::check_endpoint(&topology.card, endpoint, direction)?;
            }
        }
        Ok(())
    }

    fn check_endpoint(card: &str, endpoint: &Endpoint, direction: i32) -> io::Result<()> {
        let name = format!("hw:{card},{}", endpoint.pcm);
        let channels = endpoint.channels.get();
        let check = || {
            let mut device = Self::open(&CString::new(name.as_str())?, direction)?;
            device.check_channels(channels)
        };
        check().map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "checking PCM {name} ({}, {channels} channels): {error}",
                    endpoint.device
                ),
            )
        })
    }

    fn open(name: &CStr, direction: i32) -> io::Result<Self> {
        let mut pcm = ptr::null_mut();
        // SAFETY: ALSA receives a live C string and a writable out parameter.
        let result = unsafe { snd_pcm_open(&mut pcm, name.as_ptr(), direction, NONBLOCK) };
        check(result)?;
        NonNull::new(pcm)
            .map(Self)
            .ok_or_else(|| io::Error::other("ALSA returned a null PCM handle"))
    }

    fn check_channels(&mut self, channels: u16) -> io::Result<()> {
        let mut params = Parameters::allocate()?;
        // SAFETY: Both ALSA objects are live and exclusively borrowed.
        check(unsafe { snd_pcm_hw_params_any(self.0.as_ptr(), params.as_mut_ptr()) })?;
        // SAFETY: The initialized parameter object belongs to this PCM query.
        check(unsafe {
            snd_pcm_hw_params_test_channels(self.0.as_ptr(), params.as_mut_ptr(), channels.into())
        })
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: This instance owns the live PCM handle.
        unsafe { snd_pcm_close(self.0.as_ptr()) };
    }
}

fn check(result: i32) -> io::Result<()> {
    if result < 0 {
        return Err(io::Error::from_raw_os_error(-result));
    }
    Ok(())
}
