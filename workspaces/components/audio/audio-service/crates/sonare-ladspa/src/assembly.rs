//! Сборка описателя и переходники к вызовам хоста.
//!
//! ⚠️ Всё небезопасное крейта собрано здесь и в `ports`. Остальное - обычный Rust.
//!
//! ⚠️ **Паниковать нельзя ни в одном из переходников.** Сборка идёт с
//! `panic = abort`, а зовут их из чужого процесса: паника здесь означает упавший
//! звуковой сервер, а не сообщение об ошибке. Потому всякая беда даёт «ничего не
//! делаем», а не обрыв.

use core::ffi::{c_char, c_int, c_ulong};
use core::ptr;
use std::ffi::CString;

use crate::abi::{
    LADSPA_Data, LADSPA_Descriptor, LADSPA_Handle, LADSPA_PROPERTY_HARD_RT_CAPABLE,
    LADSPA_PROPERTY_INPLACE_BROKEN, LADSPA_PortRangeHint,
};
use crate::ports::Ports;
use crate::processor::Processor;

/// Состояние одного заведённого экземпляра.
struct State<T> {
    processor: T,
    /// Буферы, подключённые хостом. По одному на порт.
    pointers: Vec<*mut f32>,
}

/// Описатель вместе со всем, на что он ссылается.
///
/// ⚠️ Поля кроме `descriptor` не читаются нарочно: они держат в живых память, на
/// которую описатель показывает указателями. Убери их - и хост получит висячие
/// указатели на имена и пределы.
pub struct Assembled {
    #[allow(dead_code)]
    lines: Vec<CString>,
    #[allow(dead_code)]
    names_portov: Vec<*const c_char>,
    #[allow(dead_code)]
    features: Vec<c_int>,
    #[allow(dead_code)]
    hints: Vec<LADSPA_PortRangeHint>,
    descriptor: LADSPA_Descriptor,
}

// ⚠️ Обоснование: после сборки `Assembled` не меняется никогда, а указатели внутри
// показывают на его же поля. Делить такое между потоками безопасно.
unsafe impl Send for Assembled {}
unsafe impl Sync for Assembled {}

impl Assembled {
    pub fn descriptor(&self) -> *const LADSPA_Descriptor {
        &self.descriptor
    }
}

/// Собрать описатель по объявлению обработчика.
///
/// Возвращает `None`, если объявление негодное. Тогда хост просто не увидит части.
pub fn build<T: Processor>() -> Option<Assembled> {
    let o = T::descriptor();

    if let Err(why) = o.check() {
        eprintln!("sonare-ladspa: негодное объявление части: {why}");
        return None;
    }

    let mut lines = Vec::with_capacity(4 + o.ports.len());
    for s in [o.label, o.name, o.author, o.license] {
        lines.push(CString::new(s).ok()?);
    }
    for p in &o.ports {
        lines.push(CString::new(p.name).ok()?);
    }

    let names_portov: Vec<*const c_char> = lines[4..].iter().map(|s| s.as_ptr()).collect();
    let features: Vec<c_int> = o.ports.iter().map(|p| p.features()).collect();
    let hints: Vec<LADSPA_PortRangeHint> = o.ports.iter().map(|p| p.hint()).collect();

    let descriptor = LADSPA_Descriptor {
        UniqueID: o.id as c_ulong,
        Label: lines[0].as_ptr(),
        // ⚠️ INPLACE_BROKEN объявлен нарочно: он обещает нам, что хост НЕ подключит
        // один и тот же буфер и на вход, и на выход. Без этого обещания входные и
        // выходные ссылки могли бы указывать на одну память - а это нарушение
        // правил языка, а не просто неудобство. Нам общий буфер и не нужен: входов
        // два, выходов четыре.
        Properties: LADSPA_PROPERTY_HARD_RT_CAPABLE | LADSPA_PROPERTY_INPLACE_BROKEN,
        Name: lines[1].as_ptr(),
        Maker: lines[2].as_ptr(),
        Copyright: lines[3].as_ptr(),
        PortCount: o.ports.len() as c_ulong,
        PortDescriptors: features.as_ptr(),
        PortNames: names_portov.as_ptr(),
        PortRangeHints: hints.as_ptr(),
        ImplementationData: ptr::null_mut(),

        instantiate: Some(create::<T>),
        connect_port: Some(connect::<T>),
        activate: Some(start::<T>),
        run: Some(read::<T>),
        // Складывающего хода не делаем: хост обязан обойтись без него.
        run_adding: None,
        set_run_adding_gain: None,
        deactivate: Some(stop::<T>),
        cleanup: Some(ubrat::<T>),
    };

    Some(Assembled {
        lines,
        names_portov,
        features,
        hints,
        descriptor,
    })
}

/// # Safety
///
/// `h` должен быть тем, что вернул `create`, и ещё не убранным.
unsafe fn state_of<'a, T>(h: LADSPA_Handle) -> Option<&'a mut State<T>> {
    unsafe { h.cast::<State<T>>().as_mut() }
}

unsafe extern "C" fn create<T: Processor>(
    _descriptor: *const LADSPA_Descriptor,
    sample_rate: c_ulong,
) -> LADSPA_Handle {
    let Some(processor) = T::new(sample_rate as f64) else {
        return ptr::null_mut();
    };

    let port_count = T::descriptor().ports.len();
    let s = Box::new(State {
        processor,
        pointers: vec![ptr::null_mut(); port_count],
    });
    Box::into_raw(s).cast()
}

unsafe extern "C" fn connect<T: Processor>(
    h: LADSPA_Handle,
    port: c_ulong,
    slot: *mut LADSPA_Data,
) {
    let Some(s) = (unsafe { state_of::<T>(h) }) else {
        return;
    };
    // Лишний номер порта молча пропускаем: падать из-за чужой ошибки незачем.
    if let Some(u) = s.pointers.get_mut(port as usize) {
        *u = slot;
    }
}

unsafe extern "C" fn start<T: Processor>(h: LADSPA_Handle) {
    if let Some(s) = unsafe { state_of::<T>(h) } {
        s.processor.start();
    }
}

unsafe extern "C" fn read<T: Processor>(h: LADSPA_Handle, samples: c_ulong) {
    let Some(s) = (unsafe { state_of::<T>(h) }) else {
        return;
    };
    let State {
        processor,
        pointers,
    } = s;
    let mut ports = unsafe { Ports::new(pointers, samples as usize) };
    processor.read(&mut ports);
}

unsafe extern "C" fn stop<T: Processor>(h: LADSPA_Handle) {
    if let Some(s) = unsafe { state_of::<T>(h) } {
        s.processor.stop();
    }
}

unsafe extern "C" fn ubrat<T: Processor>(h: LADSPA_Handle) {
    if h.is_null() {
        return;
    }
    drop(unsafe { Box::from_raw(h.cast::<State<T>>()) });
}

#[cfg(test)]
#[path = "assembly.tests.rs"]
mod tests;
