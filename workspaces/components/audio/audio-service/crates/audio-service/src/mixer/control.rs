use std::{
    ffi::{CStr, c_void},
    io,
    ptr::{self, NonNull},
};

use super::bindings::{
    snd_ctl_elem_info_free, snd_ctl_elem_info_malloc, snd_ctl_elem_info_set_interface,
    snd_ctl_elem_info_set_name,
};

const MIXER_INTERFACE: i32 = 2;

pub(super) struct Control(NonNull<c_void>);

impl Control {
    pub(super) fn named(name: &CStr) -> io::Result<Self> {
        let mut info = ptr::null_mut();
        // SAFETY: ALSA receives a writable out pointer.
        let status = unsafe { snd_ctl_elem_info_malloc(&mut info) };
        if status < 0 {
            return Err(io::Error::from_raw_os_error(-status));
        }
        let info = NonNull::new(info).ok_or_else(|| io::Error::other("null ALSA control info"))?;
        // SAFETY: ALSA owns the initialized info object and copies the live name.
        unsafe {
            snd_ctl_elem_info_set_interface(info.as_ptr(), MIXER_INTERFACE);
            snd_ctl_elem_info_set_name(info.as_ptr(), name.as_ptr());
        }
        Ok(Self(info))
    }

    pub(super) fn as_mut_ptr(&mut self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        // SAFETY: The control owns this allocation.
        unsafe { snd_ctl_elem_info_free(self.0.as_ptr()) };
    }
}
