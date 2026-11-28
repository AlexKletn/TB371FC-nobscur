use super::*;

#[test]
fn empty_text_changes_nothing() {
    let mut n = Settings::default();
    let before = n.geometry;
    let o = apply(&mut n, "");
    assert_eq!(o.accepted, 0);
    assert!(o.ok());
    assert_eq!(n.geometry, before);
}

#[test]
fn comments_and_blank_lines_are_skipped() {
    let mut n = Settings::default();
    let o = apply(
        &mut n,
        "# всё это примечание\n\n   \n# и это\ngeometry.horizontal_mm = 300\n",
    );
    assert_eq!(o.accepted, 1);
    assert!(o.ok(), "{:?}", o.complaints);
    assert_eq!(n.geometry.horizontal_mm, 300.0);
}

#[test]
fn a_trailing_comment_is_stripped() {
    let mut n = Settings::default();
    apply(&mut n, "geometry.distance_mm = 420 # мерено линейкой\n");
    assert_eq!(n.geometry.distance_mm, 420.0);
}

#[test]
fn surrounding_whitespace_does_not_matter() {
    let mut n = Settings::default();
    apply(&mut n, "   geometry.vertical_mm   =   150   \n");
    assert_eq!(n.geometry.vertical_mm, 150.0);
}

#[test]
fn fractional_and_negative_values_are_understood() {
    let mut n = Settings::default();
    let o = apply(
        &mut n,
        "geometry.head_radius_mm = 92.5\nbass_synth.harmonic_3_db = -7.5\n",
    );
    assert_eq!(o.accepted, 2);
    assert_eq!(n.geometry.head_radius_mm, 92.5);
    assert_eq!(n.bass_synth.harmonics_db[1], -7.5);
}

#[test]
fn the_target_curve_lands_on_the_right_bands() {
    let mut n = Settings::default();
    let o = apply(
        &mut n,
        "ieq.target_47_hz_db = -3\nieq.target_19688_hz_db = 2.5\n",
    );
    assert_eq!(o.complaints, Vec::<String>::new());
    assert_eq!(n.ieq.target_db[0], -3.0);
    assert_eq!(n.ieq.target_db[GRID.len() - 1], 2.5);
}

#[test]
fn a_frequency_outside_the_grid_complains() {
    // ⚠️ Ради этого разбор идёт по образцу: назови человек 1000 Гц вместо
    // 1031 - и строка молча ничего бы не делала, а он бы слушал и гадал.
    let mut n = Settings::default();
    let o = apply(&mut n, "ieq.target_1000_hz_db = 6\n");
    assert_eq!(o.accepted, 0);
    assert_eq!(o.complaints.len(), 1);
    assert!(o.complaints[0].contains("1000"), "{:?}", o.complaints);
    assert_eq!(n.ieq.target_db, [0.0; sonare_dsp::ieq::BANDS]);
}

#[test]
fn an_unknown_key_complains_instead_of_staying_silent() {
    // ⚠️ Молча пропустить строку, которую человек написал, - худший исход:
    // он будет думать, что величина применилась.
    let mut n = Settings::default();
    let o = apply(&mut n, "geometry.width = 300\n");
    assert_eq!(o.accepted, 0);
    assert_eq!(o.complaints.len(), 1);
    assert!(o.complaints[0].contains("незнакомое"), "{:?}", o.complaints);
    assert!(o.complaints[0].contains("строка 1"), "{:?}", o.complaints);
}

#[test]
fn a_non_number_complains() {
    let mut n = Settings::default();
    let o = apply(&mut n, "geometry.horizontal_mm = широко\n");
    assert_eq!(o.accepted, 0);
    assert!(o.complaints[0].contains("не число"), "{:?}", o.complaints);
}

#[test]
fn a_line_without_an_equals_sign_complains() {
    let mut n = Settings::default();
    let o = apply(&mut n, "просто слова\n");
    assert!(o.complaints[0].contains("равенства"), "{:?}", o.complaints);
}

#[test]
fn infinity_is_rejected() {
    let mut n = Settings::default();
    let o = apply(&mut n, "geometry.distance_mm = inf\n");
    assert_eq!(o.accepted, 0);
    assert!(!o.ok());
}

#[test]
fn one_bad_line_does_not_spoil_the_rest() {
    let mut n = Settings::default();
    let o = apply(
        &mut n,
        "geometry.horizontal_mm = 285\nчепуха\ngeometry.distance_mm = 450\n",
    );
    assert_eq!(o.accepted, 2);
    assert_eq!(o.complaints.len(), 1);
    assert_eq!(n.geometry.horizontal_mm, 285.0);
    assert_eq!(n.geometry.distance_mm, 450.0);
}

#[test]
fn geometry_changes_the_derived_angle() {
    // ⚠️ Ради этого всё и заведено: померил - изменились углы и задержка.
    let mut n = Settings::default();
    apply(
        &mut n,
        "geometry.horizontal_mm = 310\ngeometry.head_radius_mm = 85\ngeometry.distance_mm = 600\n",
    );
    let far = n.geometry.crosstalk_delay_us();

    apply(&mut n, "geometry.distance_mm = 350\n");
    let close = n.geometry.crosstalk_delay_us();

    assert!(close > far, "ближе - шире угол - длиннее обход головы");
}

#[test]
fn a_missing_file_is_not_a_problem() {
    let mut n = Settings::default();
    let (path, o) = read_from(&mut n, Path::new("/такого/пути/нет/audio.conf"));
    assert!(path.is_none());
    assert!(o.ok());
    assert_eq!(o.accepted, 0);
}

#[test]
fn every_example_key_is_accepted() {
    // ⚠️ Стережёт расхождение примера настройки с разборщиком: каждое имя,
    // которое мы обещаем в поставляемом файле, должно приниматься.
    let sample = include_str!("../tests/fixtures/audio.conf");
    let mut n = Settings::default();
    let o = apply(&mut n, sample);
    assert!(
        o.ok(),
        "поставляемая настройка не разбирается: {:?}",
        o.complaints
    );
}
