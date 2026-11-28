use std::ffi::{c_char, c_int, c_uint, c_void};

#[link(name = "asound")]
unsafe extern "C" {
    pub(super) fn snd_pcm_open(
        pcm: *mut *mut c_void,
        name: *const c_char,
        stream: c_int,
        mode: c_int,
    ) -> c_int;
    pub(super) fn snd_pcm_close(pcm: *mut c_void) -> c_int;
    pub(super) fn snd_pcm_hw_params_malloc(params: *mut *mut c_void) -> c_int;
    pub(super) fn snd_pcm_hw_params_free(params: *mut c_void);
    pub(super) fn snd_pcm_hw_params_any(pcm: *mut c_void, params: *mut c_void) -> c_int;
    pub(super) fn snd_pcm_hw_params_test_channels(
        pcm: *mut c_void,
        params: *mut c_void,
        channels: c_uint,
    ) -> c_int;
}
