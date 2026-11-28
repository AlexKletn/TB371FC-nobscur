use super::*;

/// Свести ручки и буферы в один набор указателей, как это делает хост.
struct Bench {
    values: Vec<f32>,
    input: [Vec<f32>; 2],
    output: [Vec<f32>; 4],
}

impl Bench {
    fn new(samples: usize) -> Self {
        Self {
            values: vec![0.0; ports::TOTAL],
            input: core::array::from_fn(|_| vec![0.0; samples]),
            output: core::array::from_fn(|_| vec![0.0; samples]),
        }
    }

    fn knob(&mut self, id: usize, value: f32) {
        self.values[id] = value;
    }

    fn run_block(&mut self, o: &mut Spatial) {
        let samples = self.input[0].len();
        let mut pointers = vec![core::ptr::null_mut::<f32>(); ports::TOTAL];

        for (i, b) in self.input.iter_mut().enumerate() {
            pointers[ports::INPUT_L + i] = b.as_mut_ptr();
        }
        for (i, b) in self.output.iter_mut().enumerate() {
            pointers[ports::OUTPUTS[i]] = b.as_mut_ptr();
        }
        let from = ports::PREGAIN;
        for (slot, value) in pointers[from..]
            .iter_mut()
            .zip(self.values[from..].iter_mut())
        {
            *slot = value;
        }

        let mut p = unsafe { sonare_ladspa::ports::Ports::new(&pointers, samples) };
        o.read(&mut p);
    }
}

fn sample() -> Spatial {
    Spatial::with_settings(Settings::default(), 48_000.0)
}

#[test]
fn a_bad_sample_rate_is_rejected() {
    assert!(Spatial::new(0.0).is_none());
    assert!(Spatial::new(-1.0).is_none());
    assert!(Spatial::new(1_000_000.0).is_none());
    assert!(Spatial::new(f64::NAN).is_none());
}

#[test]
fn ordinary_sample_rates_are_accepted() {
    for f in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        assert!(Spatial::new(f).is_some(), "{f} Гц отвергнута");
    }
}

#[test]
fn with_no_knobs_stereo_is_just_spread_to_four() {
    let mut o = sample();
    let mut s = Bench::new(64);
    s.input[0].fill(0.5);
    s.input[1].fill(-0.25);

    s.run_block(&mut o);

    assert!(
        s.output[0].iter().all(|x| (x - 0.5).abs() < 1e-6),
        "позиция 0 - левый"
    );
    assert!(
        s.output[2].iter().all(|x| (x - 0.5).abs() < 1e-6),
        "позиция 2 - левый"
    );
    assert!(
        s.output[1].iter().all(|x| (x + 0.25).abs() < 1e-6),
        "позиция 1 - правый"
    );
    assert!(
        s.output[3].iter().all(|x| (x + 0.25).abs() < 1e-6),
        "позиция 3 - правый"
    );
}

#[test]
fn pregain_dejstvuet() {
    let mut o = sample();
    let mut s = Bench::new(16);
    s.input[0].fill(0.25);
    s.input[1].fill(0.25);
    s.knob(ports::PREGAIN, 6.0);

    s.run_block(&mut o);

    assert!(
        (s.output[0][0] - 0.5).abs() < 0.01,
        "получилось {}",
        s.output[0][0]
    );
}

#[test]
fn rotation_perestavlyaet_pozicii() {
    let mut o = sample();
    let mut s = Bench::new(16);
    s.input[0].fill(1.0);
    s.input[1].fill(0.0);
    s.knob(ports::ROTATION, 1.0); // по часовой

    s.run_block(&mut o);

    assert!(
        s.output[2].iter().all(|x| *x == 1.0),
        "левый должен уйти в позицию 2"
    );
    assert!(
        s.output[0].iter().all(|x| *x == 0.0),
        "в позиции 0 теперь правый"
    );
}

#[test]
fn a_fractional_rotation_value_is_rounded() {
    let mut o = sample();
    let mut s = Bench::new(8);
    s.input[0].fill(1.0);
    s.knob(ports::ROTATION, 2.6); // хост вправе прислать не целое
    s.run_block(&mut o);
    // 2,6 округляется до 3 - вверх ногами, левый уходит в позицию 3.
    assert!(s.output[3].iter().all(|x| *x == 1.0));
}

#[test]
fn bands_are_recomputed_only_when_they_change() {
    let mut o = sample();
    let mut s = Bench::new(8);

    s.run_block(&mut o);
    assert!(o.bands().iter().all(|p| p.gain_db == 0.0));

    s.knob(ports::FIRST_BAND + 11, 6.0); // 3000 Гц
    s.run_block(&mut o);
    assert_eq!(o.bands()[11].gain_db, 6.0);
    assert_eq!(o.bands()[10].gain_db, 0.0, "соседнюю не трогать");

    // Повторный прогон без движения ручек ничего не меняет.
    s.run_block(&mut o);
    assert_eq!(o.bands()[11].gain_db, 6.0);
}

#[test]
fn a_band_is_clamped_to_its_limit() {
    // Хост не обязан соблюдать объявленные пределы.
    let mut o = sample();
    let mut s = Bench::new(8);
    s.knob(ports::FIRST_BAND, 1000.0);
    s.run_block(&mut o);
    assert_eq!(o.bands()[0].gain_db, ports::BAND_LIMIT);
}

#[test]
fn the_bass_synth_is_switched_on_by_its_knob() {
    let settings = Settings {
        bass_synth: sonare_dsp::BassSynthSettings {
            base_bass: 30.0,
            base_treble: 155.0,
            blend_bass: 95.0,
            blend_treble: 480.0,
            cutoff_do: 30.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut o = Spatial::with_settings(settings, 48_000.0);
    let mut s = Bench::new(48_000);
    for (i, slot) in s.input[0].iter_mut().enumerate() {
        *slot = 0.5 * (2.0 * core::f32::consts::PI * 60.0 * i as f32 / 48_000.0).cos();
    }
    let left = s.input[0].clone();
    s.input[1].copy_from_slice(&left);
    s.knob(ports::BASS_SYNTH, 1.0);

    s.run_block(&mut o);

    let second = sonare_dsp::spectrum::magnitude_at(&s.output[0][24_000..], 48_000.0, 120.0);
    assert!(second > 0.01, "гармоника не появилась: {second}");
}

#[test]
fn garbage_in_knobs_neither_crashes_nor_poisons_the_audio() {
    let mut o = sample();
    let mut s = Bench::new(64);
    s.input[0].fill(0.5);
    s.input[1].fill(0.5);

    for id in ports::PREGAIN..ports::TOTAL {
        s.knob(id, f32::NAN);
    }
    s.run_block(&mut o);

    for (position, channel) in s.output.iter().enumerate() {
        assert!(
            channel.iter().all(|x| x.is_finite()),
            "позиция {position}: в звук ушло не-число"
        );
    }
}

#[test]
fn a_frame_larger_than_the_headroom_does_not_crash() {
    let mut o = sample();
    let mut s = Bench::new(FRAME_HEADROOM * 2);
    s.input[0].fill(0.1);
    s.run_block(&mut o);
    assert!(s.output[0].iter().all(|x| x.is_finite()));
}
