use super::*;
use core::mem::{align_of, size_of};

/// ⚠️ Стережёт единственную по-настоящему опасную ошибку в этом файле:
/// разъехавшуюся раскладку. Если она разъедется, хост прочитает мусор по
/// смещениям - и это не упадёт, а тихо повредит звук или память.
#[test]
fn descriptor_layout_matches_the_header() {
    // 11 полей до подпрограмм: 4 указателя, 2 числа c_ulong, 1 c_int,
    // 3 указателя и ещё один. Дальше 8 указателей на подпрограммы.
    let ukazatelej = 4 + 1 + 8; // Label, Name, Maker, Copyright, Impl + 8 вызовов
    let massivov = 3; // PortDescriptors, PortNames, PortRangeHints
    let ulong_words = 2; // UniqueID, PortCount

    // c_int выравнивается до размера указателя внутри структуры.
    let expected =
        (ukazatelej + massivov + ulong_words) * size_of::<*const u8>() + size_of::<*const u8>(); // Properties с добивкой

    assert_eq!(
        size_of::<LADSPA_Descriptor>(),
        expected,
        "раскладка описателя разъехалась с ladspa.h"
    );
    assert_eq!(align_of::<LADSPA_Descriptor>(), align_of::<*const u8>());
}

#[test]
fn port_limits_take_three_four_byte_words() {
    // c_int + два float, без добивки.
    assert_eq!(size_of::<LADSPA_PortRangeHint>(), 12);
}

#[test]
fn a_sample_is_single_precision() {
    assert_eq!(size_of::<LADSPA_Data>(), 4);
}

#[test]
fn port_flags_do_not_overlap() {
    let all = [
        LADSPA_PORT_INPUT,
        LADSPA_PORT_OUTPUT,
        LADSPA_PORT_CONTROL,
        LADSPA_PORT_AUDIO,
    ];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_eq!(a & b, 0, "признаки {a:#x} и {b:#x} пересекаются");
        }
    }
}
