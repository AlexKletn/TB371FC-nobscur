use super::*;
use crate::band::Band;
use crate::spectrum::{self, tone};

const FD: f32 = 48_000.0;

/// Прогнать кадр и вернуть четыре выходных канала.
fn run_block(chain: &mut Chain, left: &[f32], right: &[f32]) -> [Vec<f32>; OUTPUTS] {
    let n = left.len();
    let mut output: [Vec<f32>; OUTPUTS] = core::array::from_fn(|_| vec![0.0; n]);
    {
        let mut refs: Vec<&mut [f32]> = output.iter_mut().map(|b| b.as_mut_slice()).collect();
        chain.process([left, right], &mut refs);
    }
    output
}

#[test]
fn default_chain_only_spreads_channels() {
    let mut chain = Chain::new(&Settings::default(), FD);
    let left = tone(1000.0, FD, 0.5, 512);
    let right = tone(3000.0, FD, 0.3, 512);

    let output = run_block(&mut chain, &left, &right);

    assert_eq!(output[0], left, "позиция 0 - левый как есть");
    assert_eq!(output[2], left, "позиция 2 - тот же левый");
    assert_eq!(output[1], right, "позиция 1 - правый как есть");
    assert_eq!(output[3], right, "позиция 3 - тот же правый");
}

#[test]
fn rotation_permutes_positions() {
    let mut chain = Chain::new(&Settings::default(), FD);
    chain.set_rotation(Rotation::Clockwise);

    let left = vec![1.0f32; 16];
    let right = vec![-1.0f32; 16];
    let output = run_block(&mut chain, &left, &right);

    // По часовой: канал 0 уходит в позицию 2, канал 1 - в позицию 0.
    assert_eq!(output[2], left, "канал 0 должен уйти в позицию 2");
    assert_eq!(output[0], right, "канал 1 должен уйти в позицию 0");
}

#[test]
fn rotation_changes_on_the_fly() {
    let mut chain = Chain::new(&Settings::default(), FD);
    let left = vec![1.0f32; 8];
    let right = vec![0.0f32; 8];

    assert_eq!(run_block(&mut chain, &left, &right)[0], left);
    chain.set_rotation(Rotation::UpsideDown);
    assert_eq!(run_block(&mut chain, &left, &right)[3], left);
    chain.set_rotation(Rotation::Straight);
    assert_eq!(run_block(&mut chain, &left, &right)[0], left);
}

#[test]
fn equalizer_works_per_channel() {
    let mut n = Settings::default();
    // 3000 Гц только на позиции 1
    n.equalizer[1][11].gain_db = 9.0;
    let mut chain = Chain::new(&n, FD);

    let s = tone(3000.0, FD, 0.4, 24_000);
    let output = run_block(&mut chain, &s, &s);

    let settled = 12_000;
    let s_correction = spectrum::magnitude_at(&output[1][settled..], FD, 3000.0);
    let without = spectrum::magnitude_at(&output[0][settled..], FD, 3000.0);

    assert!(
        s_correction > without * 2.5,
        "поправка не применилась: {s_correction} против {without}"
    );
    assert!(
        (without - 0.4).abs() < 0.02,
        "соседний канал изменился: {without}"
    );
}

#[test]
fn bass_synth_adds_harmonics_to_all_channels() {
    let n = Settings {
        bass_synth: crate::BassSynthSettings {
            enabled: true,
            base_bass: 30.0,
            base_treble: 155.0,
            blend_bass: 95.0,
            blend_treble: 480.0,
            cutoff_do: 30.0,
            ..Default::default()
        },
        ..Settings::default()
    };
    let mut chain = Chain::new(&n, FD);

    let s = tone(60.0, FD, 0.5, 48_000);
    let output = run_block(&mut chain, &s, &s);

    for (position, channel) in output.iter().enumerate() {
        let v = spectrum::magnitude_at(&channel[24_000..], FD, 120.0);
        assert!(v > 0.01, "в позиции {position} нет гармоники: {v}");
    }
}

#[test]
fn pregain_works() {
    let n = Settings {
        pregain_db: 6.0,
        ..Settings::default()
    };
    let mut chain = Chain::new(&n, FD);

    let output = run_block(&mut chain, &[0.5; 16], &[0.5; 16]);
    assert!(
        (output[0][0] - 1.0).abs() < 0.01,
        "получилось {}",
        output[0][0]
    );
}

#[test]
fn mismatched_lengths_do_not_crash() {
    let mut chain = Chain::new(&Settings::default(), FD);
    let mut output: [Vec<f32>; OUTPUTS] = core::array::from_fn(|_| vec![0.0; 4]);
    let mut refs: Vec<&mut [f32]> = output.iter_mut().map(|b| b.as_mut_slice()).collect();
    chain.process([&[1.0; 32], &[1.0; 7]], &mut refs);
    assert_eq!(output[0], vec![1.0; 4]);
}

#[test]
fn empty_frame_does_not_crash() {
    let mut chain = Chain::new(&Settings::default(), FD);
    let mut refs: Vec<&mut [f32]> = Vec::new();
    chain.process([&[], &[]], &mut refs);
}

#[test]
fn too_few_outputs_does_not_crash() {
    // Оболочка может ошибиться в числе портов - падать из-за этого нельзя.
    let mut chain = Chain::new(&Settings::default(), FD);
    let mut a = vec![0.0f32; 8];
    let mut b = vec![0.0f32; 8];
    let mut refs: Vec<&mut [f32]> = vec![a.as_mut_slice(), b.as_mut_slice()];
    chain.process([&[1.0; 8], &[1.0; 8]], &mut refs);
    assert_eq!(a, vec![0.0; 8], "при нехватке портов ничего не писать");
}

#[test]
fn full_chain_never_produces_non_numbers() {
    let mut n = Settings {
        pregain_db: 3.0,
        bass_synth: crate::BassSynthSettings {
            enabled: true,
            base_bass: 30.0,
            base_treble: 155.0,
            blend_bass: 95.0,
            blend_treble: 480.0,
            cutoff_do: 30.0,
            ..Default::default()
        },
        virtualizer: crate::VirtualizerSettings {
            enabled: true,
            amount: 0.7,
            ..Default::default()
        },
        ..Settings::default()
    };
    for channel in &mut n.equalizer {
        *channel = Band::even_grid()
            .into_iter()
            .map(|mut p| {
                p.gain_db = 6.0;
                p
            })
            .collect();
    }
    n.rotation = Rotation::CounterClockwise;

    let mut chain = Chain::new(&n, FD);
    let left = tone(60.0, FD, 0.9, 48_000);
    let right = tone(1000.0, FD, 0.9, 48_000);
    let output = run_block(&mut chain, &left, &right);

    for (position, channel) in output.iter().enumerate() {
        assert!(
            channel.iter().all(|x| x.is_finite()),
            "позиция {position}: цепь дала не-число"
        );
    }
}

#[test]
fn repeated_run_gives_the_same_result() {
    // Цепь без входного сигнала не должна сама себя раскачивать.
    let n = Settings {
        bass_synth: crate::BassSynthSettings {
            enabled: true,
            base_bass: 30.0,
            base_treble: 155.0,
            blend_bass: 95.0,
            blend_treble: 480.0,
            cutoff_do: 30.0,
            ..Default::default()
        },
        ..Settings::default()
    };
    let mut chain = Chain::new(&n, FD);

    let silence = vec![0.0f32; 4800];
    for _ in 0..3 {
        let output = run_block(&mut chain, &silence, &silence);
        let largest = output[0].iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(largest < 1e-6, "из тишины появилось {largest}");
    }
}
