use super::*;
use crate::descriptor::Descriptor;
use crate::port::{DefaultValue, Port};
use std::ffi::CStr;

/// Обработчик-образец: умножает вход на значение ручки.
struct Sample {
    frequency: f64,
    launches: u32,
}

impl Processor for Sample {
    fn descriptor() -> Descriptor {
        Descriptor {
            id: 6000,
            label: "sample",
            name: "Образец",
            author: "проверка",
            license: "GPL-2.0-only",
            ports: vec![
                Port::audio_in("Вход"),
                Port::audio_out("Выход"),
                Port::knob("Множитель", 0.0, 4.0, DefaultValue::Edinica),
            ],
        }
    }

    fn new(sample_rate: f64) -> Option<Self> {
        if sample_rate <= 0.0 {
            return None;
        }
        Some(Self {
            frequency: sample_rate,
            launches: 0,
        })
    }

    fn start(&mut self) {
        self.launches += 1;
    }

    fn read(&mut self, ports: &mut Ports<'_>) {
        let multiplier = ports.control(2, 1.0);
        let input: Vec<f32> = ports.input(0).to_vec();
        if let Some([output]) = ports.outputs([1]) {
            for (slot, x) in output.iter_mut().zip(&input) {
                *slot = x * multiplier;
            }
        }
    }
}

#[test]
fn the_descriptor_describes_itself_correctly() {
    let s = build::<Sample>().expect("образец должен собраться");
    let o = unsafe { &*s.descriptor() };

    assert_eq!(o.UniqueID, 6000);
    assert_eq!(o.PortCount, 3);
    assert_eq!(unsafe { CStr::from_ptr(o.Label) }.to_str(), Ok("sample"));
    assert_eq!(unsafe { CStr::from_ptr(o.Name) }.to_str(), Ok("Образец"));
    assert!(o.Properties & LADSPA_PROPERTY_HARD_RT_CAPABLE != 0);
    assert!(o.instantiate.is_some());
    assert!(o.run_adding.is_none(), "складывающего хода мы не объявляем");
}

#[test]
fn port_names_arrive_intact() {
    let s = build::<Sample>().unwrap();
    let o = unsafe { &*s.descriptor() };

    let names: Vec<&str> = (0..o.PortCount as usize)
        .map(|i| {
            unsafe { CStr::from_ptr(*o.PortNames.add(i)) }
                .to_str()
                .unwrap()
        })
        .collect();
    assert_eq!(names, vec!["Вход", "Выход", "Множитель"]);
}

#[test]
fn moving_the_assembled_plugin_keeps_pointers_valid() {
    // ⚠️ Стережёт настоящую ловушку: описатель показывает указателями внутрь
    // собственных полей. Если бы они переезжали при перемещении, хост получил бы
    // висячие указатели. Буферы Vec при перемещении не переезжают - вот проверка.
    let s = build::<Sample>().unwrap();
    let v_korobke = Box::new(s);
    let o = unsafe { &*v_korobke.descriptor() };
    assert_eq!(unsafe { CStr::from_ptr(o.Label) }.to_str(), Ok("sample"));
}

/// Полный оборот, как его делает хост: завести, подключить, пустить, считать.
#[test]
fn a_full_round_trip_through_the_host_calls() {
    let s = build::<Sample>().unwrap();
    let o = unsafe { &*s.descriptor() };

    let h = unsafe { (o.instantiate.unwrap())(s.descriptor(), 48_000) };
    assert!(!h.is_null());

    let mut input = [1.0f32, 2.0, 3.0, 4.0];
    let mut output = [0.0f32; 4];
    let mut multiplier = 3.0f32;

    unsafe {
        (o.connect_port.unwrap())(h, 0, input.as_mut_ptr());
        (o.connect_port.unwrap())(h, 1, output.as_mut_ptr());
        (o.connect_port.unwrap())(h, 2, &mut multiplier);
        (o.activate.unwrap())(h);
        (o.run.unwrap())(h, 4);
        (o.deactivate.unwrap())(h);
        (o.cleanup.unwrap())(h);
    }

    assert_eq!(output, [3.0, 6.0, 9.0, 12.0]);
}

#[test]
fn running_with_no_ports_connected_does_not_crash() {
    // Хост вправе позвать run до того, как подключил всё.
    let s = build::<Sample>().unwrap();
    let o = unsafe { &*s.descriptor() };
    let h = unsafe { (o.instantiate.unwrap())(s.descriptor(), 48_000) };

    unsafe {
        (o.run.unwrap())(h, 64);
        (o.cleanup.unwrap())(h);
    }
}

#[test]
fn an_out_of_range_port_index_does_not_crash() {
    let s = build::<Sample>().unwrap();
    let o = unsafe { &*s.descriptor() };
    let h = unsafe { (o.instantiate.unwrap())(s.descriptor(), 48_000) };

    let mut gde_to = 0.0f32;
    unsafe {
        (o.connect_port.unwrap())(h, 999, &mut gde_to);
        (o.run.unwrap())(h, 0);
        (o.cleanup.unwrap())(h);
    }
}

#[test]
fn a_refused_instantiation_returns_null_not_a_crash() {
    let s = build::<Sample>().unwrap();
    let o = unsafe { &*s.descriptor() };
    let h = unsafe { (o.instantiate.unwrap())(s.descriptor(), 0) };
    assert!(h.is_null(), "при нулевой частоте образец отказывается");

    // ⚠️ И все остальные вызовы с пустотой обязаны молчать, а не падать.
    unsafe {
        (o.connect_port.unwrap())(h, 0, ptr::null_mut());
        (o.activate.unwrap())(h);
        (o.run.unwrap())(h, 64);
        (o.deactivate.unwrap())(h);
        (o.cleanup.unwrap())(h);
    }
}

#[test]
fn the_sample_rate_reaches_the_processor() {
    let s = build::<Sample>().unwrap();
    let o = unsafe { &*s.descriptor() };
    let h = unsafe { (o.instantiate.unwrap())(s.descriptor(), 44_100) };

    let state = unsafe { state_of::<Sample>(h) }.unwrap();
    assert_eq!(state.processor.frequency, 44_100.0);
    assert_eq!(state.processor.launches, 0);

    unsafe { (o.activate.unwrap())(h) };
    let state = unsafe { state_of::<Sample>(h) }.unwrap();
    assert_eq!(state.processor.launches, 1);

    unsafe { (o.cleanup.unwrap())(h) };
}
