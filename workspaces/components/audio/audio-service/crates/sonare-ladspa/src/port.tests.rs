use super::*;

#[test]
fn audio_ports_are_flagged_as_audio() {
    let vh = Port::audio_in("вход");
    assert_eq!(
        vh.features(),
        abi::LADSPA_PORT_INPUT | abi::LADSPA_PORT_AUDIO
    );

    let vy = Port::audio_out("выход");
    assert_eq!(
        vy.features(),
        abi::LADSPA_PORT_OUTPUT | abi::LADSPA_PORT_AUDIO
    );
}

#[test]
fn a_knob_is_always_an_input() {
    // ⚠️ Управляющих ВЫХОДОВ мы не делаем: хост не обязан их читать, и полагаться
    // на них нельзя.
    let r = Port::knob("ширина", 0.0, 1.0, DefaultValue::Zero);
    assert_eq!(
        r.features(),
        abi::LADSPA_PORT_INPUT | abi::LADSPA_PORT_CONTROL
    );
}

#[test]
fn a_knob_carries_its_own_limits() {
    let r = Port::knob("усиление", -12.0, 12.0, DefaultValue::Seredina);
    let p = r.hint();
    assert_eq!(p.LowerBound, -12.0);
    assert_eq!(p.UpperBound, 12.0);
    assert!(p.HintDescriptor & abi::LADSPA_HINT_BOUNDED_BELOW != 0);
    assert!(p.HintDescriptor & abi::LADSPA_HINT_BOUNDED_ABOVE != 0);
    assert!(p.HintDescriptor & abi::LADSPA_HINT_DEFAULT_MIDDLE != 0);
}

#[test]
fn stepped_knobs_are_flagged_integer() {
    let s = Port::stages("поворот", 0, 3, DefaultValue::Lower);
    assert!(s.hint().HintDescriptor & abi::LADSPA_HINT_INTEGER != 0);
    assert_eq!(s.hint().UpperBound, 3.0);
}

#[test]
fn a_toggle_is_flagged_and_keeps_its_default() {
    let vykl = Port::toggle("низы", false);
    let p = vykl.hint();
    assert!(p.HintDescriptor & abi::LADSPA_HINT_TOGGLED != 0);
    assert!(p.HintDescriptor & abi::LADSPA_HINT_DEFAULT_0 != 0);

    let enabled = Port::toggle("низы", true);
    assert!(enabled.hint().HintDescriptor & abi::LADSPA_HINT_DEFAULT_1 != 0);
}

#[test]
fn an_audio_port_has_no_limits() {
    let p = Port::audio_in("вход").hint();
    assert_eq!(p.HintDescriptor, 0);
}
