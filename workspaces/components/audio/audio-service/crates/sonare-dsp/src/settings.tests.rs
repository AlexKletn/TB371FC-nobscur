use super::*;
use crate::band;

#[test]
fn default_settings_do_nothing() {
    let n = Settings::default();
    assert!(
        !n.does_anything(),
        "начальная настройка должна быть прозрачной"
    );
}

#[test]
fn each_channel_has_its_own_grid() {
    let n = Settings::default();
    assert_eq!(n.equalizer.len(), OUTPUTS);
    for channel in &n.equalizer {
        assert_eq!(channel.len(), band::GRID.len());
    }
}

#[test]
fn bands_are_set_per_channel_independently() {
    let mut n = Settings::default();
    n.equalizer[2][5].gain_db = 3.0;

    assert_eq!(n.equalizer[2][5].gain_db, 3.0);
    assert_eq!(n.equalizer[0][5].gain_db, 0.0, "соседний канал не трогать");
    assert!(n.does_anything());
}

#[test]
fn the_overall_correction_applies_to_all_four() {
    let mut n = Settings::default();
    n.set_band_all(7, -4.0);
    for channel in &n.equalizer {
        assert_eq!(channel[7].gain_db, -4.0);
    }
}

#[test]
fn a_nonexistent_band_does_not_crash() {
    let mut n = Settings::default();
    n.set_band_all(999, 6.0);
    assert!(!n.does_anything());
}

#[test]
fn six_db_of_pregain_doubles() {
    let n = Settings {
        pregain_db: 6.0,
        ..Settings::default()
    };
    assert!((n.pregain() - 2.0).abs() < 0.01);
    assert!(n.does_anything());
}
