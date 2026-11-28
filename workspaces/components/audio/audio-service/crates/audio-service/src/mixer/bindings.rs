use std::ffi::{c_char, c_int, c_void};

#[link(name = "asound")]
unsafe extern "C" {
    pub(super) fn snd_ctl_open(ctl: *mut *mut c_void, name: *const c_char, mode: c_int) -> c_int;
    pub(super) fn snd_ctl_close(ctl: *mut c_void) -> c_int;
    pub(super) fn snd_ctl_elem_info_malloc(info: *mut *mut c_void) -> c_int;
    pub(super) fn snd_ctl_elem_info_free(info: *mut c_void);
    pub(super) fn snd_ctl_elem_info_set_interface(info: *mut c_void, interface: c_int);
    pub(super) fn snd_ctl_elem_info_set_name(info: *mut c_void, name: *const c_char);
    pub(super) fn snd_ctl_elem_info(ctl: *mut c_void, info: *mut c_void) -> c_int;
}
