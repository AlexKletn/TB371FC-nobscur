use super::*;
use crate::spectrum::tone;

const FD: f32 = 48_000.0;

fn enabled(target_db: [f32; BANDS]) -> Ieq {
    Ieq::new(
        &IeqSettings {
            enabled: true,
            amount: 1.0,
            target_db,
            limit_db: 6.0,
        },
        FD,
    )
}

/// Ровный шум: есть во всех полосах. Свой, чтобы испытание было
/// повторяемым, а не зависело от источника случайных чисел.
fn noise(samples: usize) -> Vec<f32> {
    let mut state: u32 = 12345;
    (0..samples)
        .map(|_| {
            state = state.wrapping_mul(1103515245).wrapping_add(12345);
            (state >> 16) as f32 / 32768.0 - 1.0
        })
        .map(|x| x * 0.2)
        .collect()
}

/// Прогнать сигнал подольше, чтобы поправки установились.
fn settle(ieq: &mut Ieq, signal: &[f32], razov: usize) {
    for _ in 0..razov {
        let mut l = signal.to_vec();
        let mut p = signal.to_vec();
        ieq.process(&mut l, &mut p);
    }
}

#[test]
fn disabled_changes_nothing() {
    let mut i = Ieq::new(&IeqSettings::default(), FD);
    assert!(!i.enabled());

    let s = tone(1000.0, FD, 0.5, 512);
    let (mut l, mut p) = (s.clone(), s.clone());
    i.process(&mut l, &mut p);
    assert_eq!(l, s);
}

#[test]
fn corrections_freeze_in_silence() {
    // ⚠️ Стережёт настоящую опасность: спектр тишины - это шум измерителя,
    // и сведение его к цели загнало бы фильтры в упор по случайным числам.
    let mut target = [0.0; BANDS];
    target[10] = 12.0;
    let mut i = enabled(target);

    settle(&mut i, &vec![0.0; 4800], 20);

    assert!(
        i.gain_db().iter().all(|u| u.abs() < 0.01),
        "поправки поехали на тишине: {:?}",
        i.gain_db()
    );
}

#[test]
fn a_hump_in_the_recording_is_cut() {
    // Цель ровная, а в записи горб на 1 кГц - его и должно срезать.
    let mut i = enabled([0.0; BANDS]);

    // 1000 Гц - между полосами 844 и 1031; берём 1031.
    let gorb: Vec<f32> = (0..4800)
        .map(|n| {
            let t = n as f32 / FD;
            0.05 * (2.0 * core::f32::consts::PI * 300.0 * t).cos()
                + 0.5 * (2.0 * core::f32::consts::PI * 1031.0 * t).cos()
        })
        .collect();

    settle(&mut i, &gorb, 40);

    let u = i.gain_db();
    let id_1031 = GRID.iter().position(|c| *c == 1031.0).unwrap();
    assert!(
        u[id_1031] < -1.0,
        "полоса 1031 Гц не срезана: {}",
        u[id_1031]
    );
}

#[test]
fn the_target_lifts_what_it_asks_for() {
    // ⚠️ Цель - это ФОРМА: просим верх выше среднего, и он должен подняться
    // относительно остального.
    let mut target = [0.0; BANDS];
    for c in target.iter_mut().skip(15) {
        *c = 10.0;
    }

    // ⚠️ Сравниваем с ТЕМ ЖЕ сигналом при ровной цели, а не с нулём. Первым
    // заходом я взял белый шум и потребовал, чтобы верх ушёл вверх - а он
    // ушёл вниз, и правильно: в постояннодобротном наборе полос белый шум
    // сам по себе поднимается к верху сильнее, чем цель просила, и ступень
    // его срезала. Испытание проверяло не то. Что делает ЦЕЛЬ - видно
    // только в разнице между двумя прогонами одного сигнала.
    let signal = noise(4800);
    let rovno = {
        let mut i = enabled([0.0; BANDS]);
        settle(&mut i, &signal, 60);
        i.gain_db()
    };
    let with_target = {
        let mut i = enabled(target);
        settle(&mut i, &signal, 60);
        i.gain_db()
    };

    let shift: Vec<f32> = (0..BANDS).map(|n| with_target[n] - rovno[n]).collect();
    let treble: f32 = shift[15..].iter().sum::<f32>() / 5.0;
    let bass: f32 = shift[..5].iter().sum::<f32>() / 5.0;
    assert!(
        treble > bass + 2.0,
        "верх {treble}, низ {bass} - цель не подтянула"
    );
}

#[test]
fn an_overall_target_shift_changes_nothing() {
    // ⚠️ Главное свойство: цель это форма. Подняв ВСЮ цель на 10 дБ, мы не
    // должны получить ничего нового - иначе ступень работала бы громкостью.
    let signal: Vec<f32> = (0..4800)
        .map(|n| {
            let t = n as f32 / FD;
            0.3 * (2.0 * core::f32::consts::PI * 656.0 * t).cos()
                + 0.1 * (2.0 * core::f32::consts::PI * 5813.0 * t).cos()
        })
        .collect();

    let mut even = enabled([0.0; BANDS]);
    let mut shifted = enabled([10.0; BANDS]);
    settle(&mut even, &signal, 30);
    settle(&mut shifted, &signal, 30);

    for (a, b) in even.gain_db().iter().zip(&shifted.gain_db()) {
        assert!(
            (a - b).abs() < 0.01,
            "сдвиг цели изменил поправку: {a} против {b}"
        );
    }
}

#[test]
fn a_band_reads_unity_at_its_own_frequency() {
    // ⚠️ Главный сторож измерителя. Полосовое звено крейта построено в форме
    // «постоянная крутизна склонов»: в центре оно усиливает В ДОБРОТНОСТЬ
    // раз, а каскад из трёх - в её КУБ. Добротности у нас по полосам разные,
    // и без нормировки собственное усиление гуляло на 57 дБ - от -34,8 на
    // 47 Гц до +21,8 на 5813 Гц.
    //
    // Это врала ЛИНЕЙКА, а выглядело как провал низа в сигнале. Я потерял на
    // этом два захода, правя отсечку. Испытание ловит и возврат ошибки, и
    // смену формы полосового звена в крейте.
    let mut seen = Vec::new();
    for (n, frequency) in GRID.iter().enumerate() {
        let mut i = enabled([0.0; BANDS]);
        // Долго: огибающая низких полос устанавливается медленно.
        let signal = tone(*frequency, FD, 1.0, 48_000);
        i.process(&mut signal.clone(), &mut signal.clone());
        seen.push(i.measured_db()[n]);
    }

    let largest = seen.iter().copied().fold(f32::MIN, f32::max);
    let smallest = seen.iter().copied().fold(f32::MAX, f32::min);
    assert!(
        largest - smallest < 1.0,
        "полосы читают своё же по-разному, разброс {} дБ: {:?}",
        largest - smallest,
        seen
    );
}

#[test]
fn empty_bands_are_not_driven_up() {
    // ⚠️ Стережёт изъян, который испытание и вскрыло: в полосе, где ничего
    // нет, разница с целью выходит огромной, и без отсечки поправка упирается
    // в предел - поднимая один шум измерителя.
    //
    // ⚠️ Сигнал ниже 500 Гц, а смотрим самый верх - четыре с лишним октавы
    // прочь. Ближе смотреть НЕЛЬЗЯ: склоны наших полос настоящие, и через
    // одну-две полосы сигнал виден на -10 дБ по праву. Первым заходом я
    // требовал нуля от ВСЕХ полос при чистом тоне и получил ложный сбой.
    let mut i = enabled([0.0; BANDS]);
    let nizkij: Vec<f32> = (0..4800)
        .map(|n| {
            let t = n as f32 / FD;
            0.3 * (2.0 * core::f32::consts::PI * 234.0 * t).cos()
                + 0.2 * (2.0 * core::f32::consts::PI * 469.0 * t).cos()
        })
        .collect();
    settle(&mut i, &nizkij, 60);

    let u = i.gain_db();
    for n in 16..BANDS {
        assert!(
            u[n].abs() < 1.0,
            "пустая полоса {} уехала на {}",
            GRID[n],
            u[n]
        );
    }
}

#[test]
fn the_limit_is_respected() {
    let mut target = [0.0; BANDS];
    target[0] = 60.0; // заведомо недостижимо
    let mut i = Ieq::new(
        &IeqSettings {
            enabled: true,
            amount: 1.0,
            target_db: target,
            limit_db: 4.0,
        },
        FD,
    );

    let s = tone(656.0, FD, 0.3, 4800);
    settle(&mut i, &s, 80);

    assert!(
        i.gain_db().iter().all(|u| u.abs() <= 4.01),
        "предел нарушен: {:?}",
        i.gain_db()
    );
}

#[test]
fn corrections_move_smoothly() {
    // ⚠️ За один пересчёт поправка не должна прыгать: слышно как «дыхание».
    let mut target = [0.0; BANDS];
    target[19] = 12.0;
    let mut i = enabled(target);

    let s = tone(656.0, FD, 0.3, RECOMPUTE_STEP + 10);
    let (mut l, mut p) = (s.clone(), s.clone());
    i.process(&mut l, &mut p);

    let after_one = i.gain_db();
    assert!(
        after_one.iter().all(|u| u.abs() < 1.0),
        "за один пересчёт ушло далеко: {after_one:?}"
    );
}

#[test]
fn non_numbers_do_not_crash() {
    let mut i = enabled([0.0; BANDS]);
    i.set(f32::NAN, &[f32::INFINITY; BANDS]);

    let s = tone(1000.0, FD, 0.5, 2000);
    let (mut l, mut p) = (s.clone(), s.clone());
    i.process(&mut l, &mut p);
    assert!(l.iter().all(|x| x.is_finite()));
}

#[test]
fn empty_frame_does_not_crash() {
    let mut i = enabled([0.0; BANDS]);
    i.process(&mut [], &mut []);
}
