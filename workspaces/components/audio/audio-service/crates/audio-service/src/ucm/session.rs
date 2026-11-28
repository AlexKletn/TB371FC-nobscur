use std::{
    ffi::{CStr, CString, c_void},
    io,
    ptr::{self, NonNull},
};

use audio_topology::Topology;

use super::bindings::{
    free, snd_use_case_get, snd_use_case_mgr_close, snd_use_case_mgr_open, snd_use_case_set,
};

pub(crate) struct Session(NonNull<c_void>);

impl Session {
    pub(crate) fn apply(topology: &Topology) -> io::Result<()> {
        let verb = CString::new(topology.verb.as_str())?;
        let playback = topology
            .playback
            .as_ref()
            .map(|endpoint| CString::new(endpoint.device.as_str()))
            .transpose()?;
        let capture = topology
            .capture
            .as_ref()
            .map(|endpoint| CString::new(endpoint.device.as_str()))
            .transpose()?;
        let session = Self::for_topology(topology)?;
        session.validate(topology)?;
        let result = session.set(c"_verb", &verb).and_then(|()| {
            for device in playback.iter().chain(
                capture
                    .iter()
                    .filter(|device| Some(*device) != playback.as_ref()),
            ) {
                session.set(c"_enadev", device)?;
            }
            Ok(())
        });
        if let Err(error) = result {
            if let Err(cleanup) = session.set(c"_verb", c"Inactive") {
                return Err(io::Error::other(format!(
                    "{error}. UCM cleanup failed: {cleanup}"
                )));
            }
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn check_topology(topology: &Topology) -> io::Result<()> {
        Self::for_topology(topology)?.validate(topology)
    }

    fn for_topology(topology: &Topology) -> io::Result<Self> {
        Self::open(&CString::new(format!("hw:{}", topology.card))?)
    }

    pub(super) fn get(&self, identifier: &CStr) -> io::Result<String> {
        let mut value = ptr::null();
        // SAFETY: The manager and identifier are live, and the out pointer is writable.
        let result = unsafe { snd_use_case_get(self.0.as_ptr(), identifier.as_ptr(), &mut value) };
        check(result, || format!("reading UCM {identifier:?}"))?;
        if value.is_null() {
            return Err(io::Error::other("ALSA returned a null UCM value"));
        }
        // SAFETY: ALSA returns an owned, terminated string to be freed with free().
        let value = unsafe {
            let text = CStr::from_ptr(value).to_str().map(str::to_owned);
            free(value.cast_mut().cast());
            text
        };
        value.map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    fn open(card: &CStr) -> io::Result<Self> {
        let mut manager = ptr::null_mut();
        // SAFETY: ALSA receives a writable out parameter and a live C string.
        let result = unsafe { snd_use_case_mgr_open(&mut manager, card.as_ptr()) };
        check(result, || format!("opening UCM card {card:?}"))?;
        NonNull::new(manager)
            .map(Self)
            .ok_or_else(|| io::Error::other("ALSA returned a null UCM manager"))
    }

    fn set(&self, identifier: &CStr, value: &CStr) -> io::Result<()> {
        // SAFETY: The session owns the live manager and both C strings outlive the call.
        let result =
            unsafe { snd_use_case_set(self.0.as_ptr(), identifier.as_ptr(), value.as_ptr()) };
        check(result, || {
            format!("setting UCM {identifier:?} to {value:?}")
        })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: This session owns the manager and closes it once.
        unsafe { snd_use_case_mgr_close(self.0.as_ptr()) };
    }
}

fn check(result: i32, operation: impl FnOnce() -> String) -> io::Result<()> {
    if result < 0 {
        let source = io::Error::from_raw_os_error(-result);
        return Err(io::Error::new(
            source.kind(),
            format!("{}: {source}", operation()),
        ));
    }
    Ok(())
}
