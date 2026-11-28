use std::{
    ffi::{CString, c_void},
    io,
    ptr::{self, NonNull},
};

use super::{
    bindings::{snd_ctl_close, snd_ctl_elem_info, snd_ctl_open},
    control::Control,
};

pub(crate) struct Device(NonNull<c_void>);

impl Device {
    pub(crate) fn open(name: &str) -> io::Result<Self> {
        let id = CString::new(name)?;
        let mut handle = ptr::null_mut();
        // SAFETY: The name is terminated and the out pointer is writable.
        let status = unsafe { snd_ctl_open(&mut handle, id.as_ptr(), 0) };
        if status < 0 {
            return Err(io::Error::other(format!(
                "opening mixer {name:?}: {}",
                io::Error::from_raw_os_error(-status)
            )));
        }
        NonNull::new(handle)
            .map(Self)
            .ok_or_else(|| io::Error::other("null ALSA mixer handle"))
    }

    pub(crate) fn require_control(&mut self, name: &str) -> io::Result<()> {
        let mut control = Control::named(&CString::new(name)?)?;
        // SAFETY: The mixer and control handles are live and exclusively borrowed.
        let status = unsafe { snd_ctl_elem_info(self.0.as_ptr(), control.as_mut_ptr()) };
        if status < 0 {
            return Err(io::Error::other(format!(
                "reading mixer control {name:?}: {}",
                io::Error::from_raw_os_error(-status)
            )));
        }
        Ok(())
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: This device owns the live ALSA mixer handle.
        unsafe { snd_ctl_close(self.0.as_ptr()) };
    }
}
