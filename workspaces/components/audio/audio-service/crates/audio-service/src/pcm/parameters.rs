use std::{
    ffi::c_void,
    io,
    ptr::{self, NonNull},
};

use super::bindings::{snd_pcm_hw_params_free, snd_pcm_hw_params_malloc};

pub(super) struct Parameters(NonNull<c_void>);

impl Parameters {
    pub(super) fn allocate() -> io::Result<Self> {
        let mut params = ptr::null_mut();
        // SAFETY: ALSA receives a writable out parameter.
        let result = unsafe { snd_pcm_hw_params_malloc(&mut params) };
        if result < 0 {
            return Err(io::Error::from_raw_os_error(-result));
        }

        NonNull::new(params)
            .map(Self)
            .ok_or_else(|| io::Error::other("ALSA returned null PCM parameters"))
    }

    pub(super) fn as_mut_ptr(&mut self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Parameters {
    fn drop(&mut self) {
        // SAFETY: The parameter object owns this allocation.
        unsafe { snd_pcm_hw_params_free(self.0.as_ptr()) };
    }
}
