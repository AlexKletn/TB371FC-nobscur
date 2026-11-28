use super::*;

#[test]
fn an_unconnected_input_yields_nothing() {
    let pointers = [core::ptr::null_mut::<f32>()];
    let p = unsafe { Ports::new(&pointers, 64) };
    assert!(p.input(0).is_empty());
}

#[test]
fn a_nonexistent_index_yields_nothing() {
    let pointers: [*mut f32; 0] = [];
    let p = unsafe { Ports::new(&pointers, 64) };
    assert!(p.input(7).is_empty());
    assert_eq!(p.control(7, 0.5), 0.5);
}

#[test]
fn a_connected_input_reads_back() {
    let mut buffer = [1.0f32, 2.0, 3.0, 4.0];
    let pointers = [buffer.as_mut_ptr()];
    let p = unsafe { Ports::new(&pointers, 4) };
    assert_eq!(p.input(0), &[1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn a_knob_reads_back_and_falls_back_on_garbage() {
    let mut good = 0.75f32;
    let mut not_number = f32::NAN;
    let pointers = [&mut good as *mut f32, &mut not_number as *mut f32];
    let p = unsafe { Ports::new(&pointers, 1) };

    assert_eq!(p.control(0, 0.0), 0.75);
    // ⚠️ Не-число от хоста не должно уйти в обработку: там оно отравит фильтры.
    assert_eq!(p.control(1, 0.3), 0.3);
}

#[test]
fn outputs_are_handed_out_together() {
    let mut a = [0.0f32; 4];
    let mut b = [0.0f32; 4];
    let pointers = [a.as_mut_ptr(), b.as_mut_ptr()];
    let mut p = unsafe { Ports::new(&pointers, 4) };

    let outputs = p.outputs([0, 1]).expect("оба порта подключены");
    assert_eq!(outputs.len(), 2);
    for v in outputs {
        v.fill(1.0);
    }
    assert_eq!(a, [1.0; 4]);
    assert_eq!(b, [1.0; 4]);
}

#[test]
fn duplicate_outputs_are_rejected() {
    // ⚠️ Если бы мы этого не проверили, здесь получились бы две изменяемых
    // ссылки на один буфер.
    let mut a = [0.0f32; 4];
    let u = a.as_mut_ptr();
    let pointers = [u, u];
    let mut p = unsafe { Ports::new(&pointers, 4) };
    assert!(p.outputs([0, 1]).is_none());
}

#[test]
fn one_unconnected_output_rejects_the_whole_set() {
    let mut a = [0.0f32; 4];
    let pointers = [a.as_mut_ptr(), core::ptr::null_mut()];
    let mut p = unsafe { Ports::new(&pointers, 4) };
    assert!(p.outputs([0, 1]).is_none());
}

#[test]
fn an_empty_frame_yields_empty_buffers() {
    let mut a = [0.0f32; 4];
    let pointers = [a.as_mut_ptr()];
    let mut p = unsafe { Ports::new(&pointers, 0) };
    assert_eq!(p.samples(), 0);
    assert!(p.input(0).is_empty());
    assert!(p.outputs([0]).expect("порт подключён")[0].is_empty());
}
