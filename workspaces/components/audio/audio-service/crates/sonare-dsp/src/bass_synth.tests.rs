use super::*;
use crate::spectrum::{self, tone};

const FD: f32 = 48_000.0;
const N: usize = 48_000;

fn enabled() -> BassSynth {
    let n = BassSynthSettings {
        enabled: true,
        base_bass: 30.0,
        base_treble: 155.0,
        blend_bass: 95.0,
        blend_treble: 480.0,
        cutoff_do: 30.0,
        ..BassSynthSettings::default()
    };
    BassSynth::new(&n, FD)
}

/// Прогнать тон и вернуть обработанный левый канал.
fn run_block_tone(s: &mut BassSynth, frequency: f32, span: f32) -> Vec<f32> {
    let mut left = tone(frequency, FD, span, N);
    let mut right = left.clone();
    s.process(&mut left, &mut right);
    left
}

#[test]
fn disabled_changes_nothing() {
    let mut s = BassSynth::new(&BassSynthSettings::default(), FD);
    assert!(!s.enabled());

    let mut left = tone(60.0, FD, 0.5, 1024);
    let mut right = left.clone();
    let before = left.clone();
    s.process(&mut left, &mut right);
    assert_eq!(left, before);
}

#[test]
fn sixty_hz_produces_harmonics() {
    let mut s = enabled();
    let output = run_block_tone(&mut s, 60.0, 0.5);
    let settled = &output[N / 2..];

    // 120 и 180 Гц - внутри полосы подмешивания, они и должны появиться.
    for harmonic in [120.0, 180.0] {
        let v = spectrum::magnitude_at(settled, FD, harmonic);
        assert!(v > 0.01, "гармоники {harmonic} Гц нет: величина {v}");
    }
}

#[test]
fn no_harmonics_before_processing() {
    // Чистый тон 60 Гц не содержит 120 и 180 Гц - иначе предыдущее испытание
    // ничего не доказывает.
    let clean = tone(60.0, FD, 0.5, N);
    for harmonic in [120.0, 180.0] {
        let v = spectrum::magnitude_at(&clean[N / 2..], FD, harmonic);
        assert!(v < 0.001, "в чистом тоне уже есть {harmonic} Гц: {v}");
    }
}

#[test]
fn silence_stays_silent_without_a_click() {
    // ⚠️ Стережёт настоящую ловушку: у многочленов T2 и T4 есть постоянные
    // члены, и без приведения по огибающей тишина дала бы ровное смещение.
    let mut s = enabled();
    let mut left = vec![0.0f32; N];
    let mut right = vec![0.0f32; N];
    s.process(&mut left, &mut right);

    let largest = left.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(largest < 1e-6, "в тишине появилось {largest}");
}

#[test]
fn midrange_is_left_alone() {
    // 1 кГц вне полосы-основы: синтез не должен её касаться.
    let mut s = enabled();
    let output = run_block_tone(&mut s, 1000.0, 0.5);
    let settled = &output[N / 2..];

    let v = spectrum::magnitude_at(settled, FD, 1000.0);
    assert!((v - 0.5).abs() < 0.05, "1 кГц изменился: {v}, ждали 0,5");
}

#[test]
fn output_stays_bounded() {
    let mut s = enabled();
    for span in [0.01f32, 0.5, 1.0] {
        let output = run_block_tone(&mut s, 50.0, span);
        let largest = output.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(largest.is_finite(), "размах {span} дал не-число");
        assert!(
            largest < span * 4.0 + 0.1,
            "размах {span} разросся до {largest}"
        );
    }
}

#[test]
fn quiet_input_does_not_become_loud() {
    // Приведение по огибающей не должно превращаться в автоуровень: тихое
    // должно остаться тихим.
    let mut s = enabled();
    let gromkij = run_block_tone(&mut s, 60.0, 0.5);
    let mut s = enabled();
    let tihij = run_block_tone(&mut s, 60.0, 0.05);

    let vg = spectrum::magnitude_at(&gromkij[N / 2..], FD, 120.0);
    let vt = spectrum::magnitude_at(&tihij[N / 2..], FD, 120.0);
    assert!(
        vt < vg * 0.5,
        "тихий дал {vt}, громкий {vg} - не соразмерно"
    );
}

#[test]
fn empty_frame_does_not_crash() {
    let mut s = enabled();
    s.process(&mut [], &mut []);
}

#[test]
fn mismatched_lengths_do_not_crash() {
    let mut s = enabled();
    let mut left = vec![0.1f32; 64];
    let mut right = vec![0.1f32; 16];
    s.process(&mut left, &mut right);
}

#[test]
fn missing_band_limits_keep_synthesis_disabled() {
    let mut synth = BassSynth::new(&BassSynthSettings::default(), FD);
    synth.set_enabled(true);
    assert!(!synth.enabled());
}
