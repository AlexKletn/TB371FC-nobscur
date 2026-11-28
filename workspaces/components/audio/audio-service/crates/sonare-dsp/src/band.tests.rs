use super::*;

#[test]
fn third_octave_grid_gives_textbook_q() {
    // Ровно третьоктавная сетка вокруг 1000 Гц.
    let step = 2f32.powf(1.0 / 3.0);
    let grid: Vec<f32> = (-3..=3).map(|n| 1000.0 * step.powi(n)).collect();

    let q = q_from_neighbours(3, &grid);
    assert!((q - 4.318).abs() < 0.01, "добротность {q}, ждали 4,318");
}

#[test]
fn our_grid_gives_sane_q() {
    for (i, &f) in GRID.iter().enumerate() {
        let q = q_from_neighbours(i, &GRID);
        assert!(
            (0.5..=10.0).contains(&q),
            "полоса {f} Гц: добротность {q} вне разумного"
        );
    }
}

#[test]
fn flat_grid_boosts_nothing() {
    let bands = Band::even_grid();
    assert_eq!(bands.len(), GRID.len());
    assert!(bands.iter().all(|p| p.gain_db == 0.0));
}

#[test]
fn grid_is_ascending() {
    assert!(GRID.windows(2).all(|p| p[0] < p[1]));
}
