use super::*;

fn buffers(n: usize) -> [Vec<f32>; 4] {
    [vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]]
}

#[test]
fn left_goes_to_positions_0_and_2_by_default() {
    let m = Matrix::default();
    let mut output = buffers(4);
    m.spread(&[1.0; 4], &[0.0; 4], &mut output);

    assert_eq!(output[0], vec![1.0; 4], "позиция 0 - верхний левый");
    assert_eq!(output[2], vec![1.0; 4], "позиция 2 - нижний левый");
    assert_eq!(output[1], vec![0.0; 4], "правых быть не должно");
    assert_eq!(output[3], vec![0.0; 4], "правых быть не должно");
}

#[test]
fn right_goes_to_positions_1_and_3_by_default() {
    let m = Matrix::default();
    let mut output = buffers(4);
    m.spread(&[0.0; 4], &[1.0; 4], &mut output);

    assert_eq!(output[1], vec![1.0; 4]);
    assert_eq!(output[3], vec![1.0; 4]);
    assert_eq!(output[0], vec![0.0; 4]);
    assert_eq!(output[2], vec![0.0; 4]);
}

#[test]
fn level_is_preserved_by_default() {
    // Раз ослаблений нет, единица на входе должна давать единицу на выходе.
    let m = Matrix::default();
    let mut output = buffers(1);
    m.spread(&[1.0], &[1.0], &mut output);
    assert!(output.iter().all(|b| (b[0] - 1.0).abs() < 1e-6));
}

#[test]
fn minus_three_db_is_one_over_sqrt_two() {
    let m = Matrix::s_oslableniem(-3.0);
    let k = m.koeficient(0, 0);
    assert!((k - 0.7079).abs() < 1e-3, "множитель {k}, ждали ~0,708");
}

#[test]
fn mismatched_lengths_do_not_crash() {
    let m = Matrix::default();
    let mut output = buffers(2);
    m.spread(&[1.0; 8], &[1.0; 3], &mut output);
    assert_eq!(output[0].len(), 2);
}
