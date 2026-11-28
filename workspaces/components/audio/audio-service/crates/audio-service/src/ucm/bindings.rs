use std::ffi::{c_char, c_int, c_void};

#[link(name = "asound")]
unsafe extern "C" {
    pub(super) fn snd_use_case_mgr_open(manager: *mut *mut c_void, card: *const c_char) -> c_int;
    pub(super) fn snd_use_case_mgr_close(manager: *mut c_void) -> c_int;
    pub(super) fn snd_use_case_get(
        manager: *mut c_void,
        identifier: *const c_char,
        value: *mut *const c_char,
    ) -> c_int;
    pub(super) fn snd_use_case_set(
        manager: *mut c_void,
        identifier: *const c_char,
        value: *const c_char,
    ) -> c_int;
}

unsafe extern "C" {
    pub(super) fn free(value: *mut c_void);
}
