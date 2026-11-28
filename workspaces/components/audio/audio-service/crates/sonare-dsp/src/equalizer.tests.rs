use super::*;
use crate::spectrum::{self, tone};

const FD: f32 = 48_000.0;

/// Отклик на заданной частоте, в децибелах.
fn response(v: &mut Equalizer, frequency: f32) -> f32 {
    let mut s = tone(frequency, FD, 1.0, 24_000);
    v.process(&mut s);
    // Первую четверть отбрасываем: там ещё переходный процесс.
    let settled = &s[6_000..];
    spectrum::in_decibels(spectrum::magnitude_at(settled, FD, frequency))
}

#[test]
fn flat_grid_computes_nothing() {
    let v = Equalizer::new(&Band::even_grid(), FD);
    assert_eq!(
        v.active(),
        0,
        "при нулевых усилениях звеньев быть не должно"
    );
}

#[test]
fn flat_grid_leaves_the_signal_alone() {
    let mut v = Equalizer::new(&Band::even_grid(), FD);
    let mut s = tone(1000.0, FD, 0.5, 512);
    let before = s.clone();
    v.process(&mut s);
    assert_eq!(s, before);
}

#[test]
fn band_boosts_exactly_at_its_frequency() {
    let bands = vec![Band::new(1000.0, 2.0, 6.0)];
    let mut v = Equalizer::new(&bands, FD);
    assert_eq!(v.active(), 1);

    let db = response(&mut v, 1000.0);
    assert!((db - 6.0).abs() < 0.5, "на своей частоте {db} дБ, ждали 6");
}

#[test]
fn band_leaves_neighbours_alone() {
    let bands = vec![Band::new(1000.0, 4.0, 9.0)];
    let mut v = Equalizer::new(&bands, FD);

    for f in [100.0, 10_000.0] {
        let db = response(&mut v, f);
        assert!(db.abs() < 1.0, "на {f} Гц отклик {db} дБ, ждали около нуля");
    }
}

#[test]
fn band_can_cut_as_well_as_boost() {
    let bands = vec![Band::new(2000.0, 2.0, -8.0)];
    let mut v = Equalizer::new(&bands, FD);
    let db = response(&mut v, 2000.0);
    assert!((db + 8.0).abs() < 0.5, "ослабление {db} дБ, ждали -8");
}

#[test]
fn bands_add_up() {
    // Две полосы по +4 дБ на одной частоте должны дать примерно +8.
    let bands = vec![Band::new(1000.0, 2.0, 4.0), Band::new(1000.0, 2.0, 4.0)];
    let mut v = Equalizer::new(&bands, FD);
    let db = response(&mut v, 1000.0);
    assert!((db - 8.0).abs() < 0.5, "вместе {db} дБ, ждали 8");
}

#[test]
fn sections_exist_for_every_band() {
    let v = Equalizer::new(&Band::even_grid(), FD);
    assert_eq!(v.bands(), 20, "звенья нужны все - их потом подстраивают");
    assert_eq!(v.active(), 0, "но считать пока нечего");
}

#[test]
fn update_changes_the_response() {
    let mut v = Equalizer::new(&Band::even_grid(), FD);

    let mut bands = Band::even_grid();
    bands[11].gain_db = 6.0; // 3000 Гц
    v.update(&bands, FD);

    assert_eq!(v.active(), 1);
    let db = response(&mut v, 3000.0);
    assert!((db - 6.0).abs() < 0.6, "после обновления {db} дБ, ждали 6");

    // И обратно в ноль.
    v.update(&Band::even_grid(), FD);
    assert_eq!(v.active(), 0);
}

#[test]
fn update_with_the_same_values_changes_nothing() {
    // ⚠️ Стережёт то, ради чего обновление и заведено: если бы оно сбрасывало
    // состояние фильтра, посередине пошёл бы переходный процесс - щелчок в
    // динамике на каждое движение ручки.
    let mut bands = Band::even_grid();
    bands[11].gain_db = 6.0;
    let source = tone(3000.0, FD, 0.5, 4096);

    let mut without = source.clone();
    Equalizer::new(&bands, FD).process(&mut without);

    let mut s_update = source.clone();
    let mut v = Equalizer::new(&bands, FD);
    v.process(&mut s_update[..2048]);
    v.update(&bands, FD);
    v.process(&mut s_update[2048..]);

    for (i, (x, y)) in without.iter().zip(&s_update).enumerate() {
        assert!((x - y).abs() < 1e-5, "отсчёт {i}: {x} против {y}");
    }
}

#[test]
fn extra_bands_are_ignored_on_update() {
    let mut v = Equalizer::new(&[Band::new(1000.0, 2.0, 0.0)], FD);
    v.update(&Band::even_grid(), FD);
    assert_eq!(v.bands(), 1, "число звеньев по ходу работы не меняется");
}

#[test]
fn full_grid_never_produces_non_numbers() {
    // Крайние полосы (47 и 19688 Гц при 48 кГц) - самые опасные места.
    let bands: Vec<Band> = Band::even_grid()
        .into_iter()
        .map(|mut p| {
            p.gain_db = 6.0;
            p
        })
        .collect();

    let mut v = Equalizer::new(&bands, FD);
    assert_eq!(v.active(), 20);

    let mut s = tone(1000.0, FD, 0.5, 4800);
    v.process(&mut s);
    assert!(
        s.iter().all(|x| x.is_finite()),
        "выравнивание дало не-число"
    );
}
