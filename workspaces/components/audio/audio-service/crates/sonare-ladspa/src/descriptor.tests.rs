use super::*;
use crate::port::DefaultValue;

fn sample() -> Descriptor {
    Descriptor {
        id: 6001,
        label: "sample",
        name: "Образец",
        author: "нет",
        license: "GPL-2.0-only",
        ports: vec![
            Port::audio_in("Вход Л"),
            Port::audio_in("Вход П"),
            Port::audio_out("Выход 0"),
            Port::knob("Усиление", -12.0, 12.0, DefaultValue::Seredina),
        ],
    }
}

#[test]
fn indices_are_grouped_by_port_kind() {
    let o = sample();
    assert_eq!(o.indices(Kind::AudioIn), vec![0, 1]);
    assert_eq!(o.indices(Kind::AudioOut), vec![2]);
    assert_eq!(o.indices(Kind::Control), vec![3]);
}

#[test]
fn a_sample_descriptor_passes_the_check() {
    assert_eq!(sample().check(), Ok(()));
}

#[test]
fn a_space_in_the_label_is_caught() {
    let o = Descriptor {
        label: "с пробелом",
        ..sample()
    };
    assert!(o.check().is_err());
}

#[test]
fn a_missing_output_is_caught() {
    let o = Descriptor {
        ports: vec![Port::audio_in("Вход")],
        ..sample()
    };
    assert!(o.check().is_err());
}

#[test]
fn an_unnamed_port_is_caught() {
    let mut o = sample();
    o.ports.push(Port::audio_out(""));
    assert!(o.check().is_err());
}

#[test]
fn a_nul_byte_in_a_name_is_caught() {
    // Иначе он оборвал бы строку уже на стороне хоста.
    let mut o = sample();
    o.ports.push(Port::audio_out("пло\0хой"));
    assert!(o.check().is_err());
}
