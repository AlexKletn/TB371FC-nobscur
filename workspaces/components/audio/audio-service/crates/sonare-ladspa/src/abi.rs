//! Двоичный договор LADSPA, как он задан заголовком `ladspa.h`.
//!
//! ⚠️ Здесь **ничего своего**. Только перенос чужого объявления один в один: имена
//! полей и их порядок задаёт хост, менять нельзя. Всё удобное - в соседних файлах.
//!
//! Заголовок не менялся с версии 1.1 (2002 год). Потому и переносим руками, а не
//! берём крейт: живого крейта нет (`ladspa` заброшен в 2018), а переносить
//! неизменную дюжину объявлений дешевле, чем зависеть от заброшенного кода.

// ⚠️ Имена здесь чужие и остаются чужими: так их проще сверять с `ladspa.h`
// глазами. Переименовывать по нашим правилам - значит потерять эту сверяемость.
// Заглушено только в этом файле; во всём остальном крейте правила обычные.
#![allow(non_snake_case, non_camel_case_types)]

use core::ffi::{c_char, c_int, c_ulong, c_void};

/// Отсчёт. У LADSPA он всегда `float`.
pub type LADSPA_Data = f32;

/// Указатель на состояние составной части, как его видит хост.
pub type LADSPA_Handle = *mut c_void;

/* ── свойства составной части ─────────────────────────────────────────────── */

/// Годится для потока реального времени: не отводит память, не ждёт, не пишет.
pub const LADSPA_PROPERTY_HARD_RT_CAPABLE: c_int = 0x4;

/// Не умеет работать, когда вход и выход - один и тот же буфер.
pub const LADSPA_PROPERTY_INPLACE_BROKEN: c_int = 0x2;

/* ── вид порта ────────────────────────────────────────────────────────────── */

pub const LADSPA_PORT_INPUT: c_int = 0x1;
pub const LADSPA_PORT_OUTPUT: c_int = 0x2;
pub const LADSPA_PORT_CONTROL: c_int = 0x4;
pub const LADSPA_PORT_AUDIO: c_int = 0x8;

/* ── подсказки о пределах ─────────────────────────────────────────────────── */

pub const LADSPA_HINT_BOUNDED_BELOW: c_int = 0x1;
pub const LADSPA_HINT_BOUNDED_ABOVE: c_int = 0x2;
pub const LADSPA_HINT_TOGGLED: c_int = 0x4;
pub const LADSPA_HINT_LOGARITHMIC: c_int = 0x10;
pub const LADSPA_HINT_INTEGER: c_int = 0x20;

pub const LADSPA_HINT_DEFAULT_MINIMUM: c_int = 0x40;
pub const LADSPA_HINT_DEFAULT_LOW: c_int = 0x80;
pub const LADSPA_HINT_DEFAULT_MIDDLE: c_int = 0xC0;
pub const LADSPA_HINT_DEFAULT_HIGH: c_int = 0x100;
pub const LADSPA_HINT_DEFAULT_MAXIMUM: c_int = 0x140;
pub const LADSPA_HINT_DEFAULT_0: c_int = 0x200;
pub const LADSPA_HINT_DEFAULT_1: c_int = 0x240;

/// Пределы одного порта.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LADSPA_PortRangeHint {
    pub HintDescriptor: c_int,
    pub LowerBound: LADSPA_Data,
    pub UpperBound: LADSPA_Data,
}

/// Описатель составной части: то, что хост получает из `ladspa_descriptor`.
///
/// ⚠️ Порядок полей менять нельзя ни при каких обстоятельствах: хост читает их по
/// смещениям, а не по именам.
#[repr(C)]
pub struct LADSPA_Descriptor {
    pub UniqueID: c_ulong,
    pub Label: *const c_char,
    pub Properties: c_int,
    pub Name: *const c_char,
    pub Maker: *const c_char,
    pub Copyright: *const c_char,
    pub PortCount: c_ulong,
    pub PortDescriptors: *const c_int,
    pub PortNames: *const *const c_char,
    pub PortRangeHints: *const LADSPA_PortRangeHint,
    pub ImplementationData: *mut c_void,

    pub instantiate:
        Option<unsafe extern "C" fn(*const LADSPA_Descriptor, c_ulong) -> LADSPA_Handle>,
    pub connect_port: Option<unsafe extern "C" fn(LADSPA_Handle, c_ulong, *mut LADSPA_Data)>,
    pub activate: Option<unsafe extern "C" fn(LADSPA_Handle)>,
    pub run: Option<unsafe extern "C" fn(LADSPA_Handle, c_ulong)>,
    pub run_adding: Option<unsafe extern "C" fn(LADSPA_Handle, c_ulong)>,
    pub set_run_adding_gain: Option<unsafe extern "C" fn(LADSPA_Handle, LADSPA_Data)>,
    pub deactivate: Option<unsafe extern "C" fn(LADSPA_Handle)>,
    pub cleanup: Option<unsafe extern "C" fn(LADSPA_Handle)>,
}

#[cfg(test)]
#[path = "abi.tests.rs"]
mod tests;
