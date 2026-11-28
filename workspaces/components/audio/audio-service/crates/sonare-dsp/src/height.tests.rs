use super::*;
use crate::spectrum::{self, tone};

const FD: f32 = 48_000.0;

fn channels_from(left: &[f32], right: &[f32]) -> [Vec<f32>; OUTPUTS] {
    [left.to_vec(), right.to_vec(), left.to_vec(), right.to_vec()]
}

fn enabled(amount: f32) -> Height {
    Height::new(
        &HeightSettings {
            enabled: true,
            amount,
            ..Default::default()
        },
        FD,
    )
}

#[test]
fn disabled_changes_nothing() {
    let mut v = Height::new(&HeightSettings::default(), FD);
    assert!(!v.enabled());

    let l = tone(1000.0, FD, 0.5, 512);
    let p = tone(1500.0, FD, 0.5, 512);
    let mut k = channels_from(&l, &p);
    let before = k.clone();
    v.process(&mut k, 512);
    assert_eq!(k, before);
}

#[test]
fn zero_amount_equals_disabled() {
    let mut v = enabled(0.0);
    assert!(!v.enabled());
    let l = tone(1000.0, FD, 0.5, 256);
    let mut k = channels_from(&l, &l);
    let before = k.clone();
    v.process(&mut k, 256);
    assert_eq!(k, before);
}

#[test]
fn the_lower_pair_is_not_overwritten_by_the_upper() {
    // ⚠️ Стережёт изъян, который я едва не оставил: левый и правый берутся
    // как среднее пар, а не из одной верхней. Подадим в пары РАЗНОЕ и
    // проверим, что нижнее не пропало.
    let mut v = Height::new(
        &HeightSettings {
            enabled: true,
            amount: 1.0,
            boost_db: 0.0,
            diffuse: 0.5,
        },
        FD,
    );

    let upper = tone(1000.0, FD, 0.5, 1024);
    let lower = tone(3000.0, FD, 0.5, 1024);
    let mut k = [upper.clone(), upper.clone(), lower.clone(), lower.clone()];

    v.process(&mut k, 1024);

    // Нижнее содержимое обязано остаться в сумме пары.
    let present_3000 = spectrum::magnitude_at(
        &(0..1024).map(|i| k[0][i] + k[2][i]).collect::<Vec<f32>>(),
        FD,
        3000.0,
    );
    assert!(
        present_3000 > 0.4,
        "нижнее содержимое пропало: {present_3000}"
    );
}

#[test]
fn the_per_side_sum_is_preserved() {
    // ⚠️ Главное свойство: что убавили сверху, прибавили снизу. Без него
    // ручка высоты работала бы ещё и громкостью, а сравнивать на слух было
    // бы нечем.
    //
    // Подъём полосы отключаем: он по своей природе сумму не сохраняет, а
    // проверяем мы здесь именно разведение рассеянного.
    let mut v = Height::new(
        &HeightSettings {
            enabled: true,
            amount: 1.0,
            boost_db: 0.0,
            diffuse: 0.8,
        },
        FD,
    );

    let l = tone(1000.0, FD, 0.5, 1024);
    let p = tone(1500.0, FD, 0.3, 1024);
    let mut k = channels_from(&l, &p);

    let do_left: Vec<f32> = (0..1024).map(|i| k[0][i] + k[2][i]).collect();
    let do_pravyh: Vec<f32> = (0..1024).map(|i| k[1][i] + k[3][i]).collect();

    v.process(&mut k, 1024);

    for i in 0..1024 {
        assert!(
            (k[0][i] + k[2][i] - do_left[i]).abs() < 1e-5,
            "отсчёт {i}, левый: было {}, стало {}",
            do_left[i],
            k[0][i] + k[2][i]
        );
        assert!(
            (k[1][i] + k[3][i] - do_pravyh[i]).abs() < 1e-5,
            "отсчёт {i}, правый"
        );
    }
}

#[test]
fn diffuse_content_goes_up() {
    // Чисто разностный сигнал - то самое рассеянное. Оно должно оказаться
    // наверху больше, чем внизу.
    let mut v = Height::new(
        &HeightSettings {
            enabled: true,
            amount: 1.0,
            boost_db: 0.0,
            diffuse: 0.6,
        },
        FD,
    );

    let s = tone(1000.0, FD, 0.5, 1024);
    let protivofaza: Vec<f32> = s.iter().map(|x| -x).collect();
    let mut k = channels_from(&s, &protivofaza);

    v.process(&mut k, 1024);

    let lowpass: f32 = k[0].iter().map(|x| x.abs()).sum();
    let highpass: f32 = k[2].iter().map(|x| x.abs()).sum();
    assert!(
        lowpass > highpass * 1.5,
        "сверху {lowpass}, снизу {highpass}"
    );
}

#[test]
fn direct_content_stays_down() {
    // И обратное: то, что посередине, должно опуститься.
    let mut v = Height::new(
        &HeightSettings {
            enabled: true,
            amount: 1.0,
            boost_db: 0.0,
            diffuse: 0.6,
        },
        FD,
    );

    let s = tone(1000.0, FD, 0.5, 1024);
    let mut k = channels_from(&s, &s);

    v.process(&mut k, 1024);

    let lowpass: f32 = k[0].iter().map(|x| x.abs()).sum();
    let highpass: f32 = k[2].iter().map(|x| x.abs()).sum();
    assert!(
        highpass > lowpass * 1.5,
        "снизу {highpass}, сверху {lowpass}"
    );
}

#[test]
fn height_band_rises_on_the_top_pair_and_falls_on_the_bottom() {
    // ⚠️ Суть способа: направленная полоса Блауэрта около 8 кГц. Сверху её
    // поднимаем, снизу опускаем - на этом высота и держится.
    let mut v = Height::new(
        &HeightSettings {
            enabled: true,
            amount: 1.0,
            boost_db: 6.0,
            diffuse: 0.0,
        },
        FD,
    );

    let s = tone(HEIGHT_BAND, FD, 0.4, 24_000);
    let mut k = channels_from(&s, &s);
    v.process(&mut k, 24_000);

    let settled = 12_000;
    let lowpass = spectrum::magnitude_at(&k[0][settled..], FD, HEIGHT_BAND);
    let highpass = spectrum::magnitude_at(&k[2][settled..], FD, HEIGHT_BAND);

    // +6 дБ против -6 дБ - это вчетверо.
    assert!(
        lowpass > highpass * 3.0,
        "сверху {lowpass}, снизу {highpass}"
    );
    assert!(
        (lowpass / 0.4 - 2.0).abs() < 0.2,
        "подъём {}",
        lowpass / 0.4
    );
}

#[test]
fn the_midrange_is_left_alone() {
    let mut v = Height::new(
        &HeightSettings {
            enabled: true,
            amount: 1.0,
            boost_db: 6.0,
            diffuse: 0.0,
        },
        FD,
    );

    let s = tone(500.0, FD, 0.4, 24_000);
    let mut k = channels_from(&s, &s);
    v.process(&mut k, 24_000);

    let v500 = spectrum::magnitude_at(&k[0][12_000..], FD, 500.0);
    assert!((v500 - 0.4).abs() < 0.03, "500 Гц изменилось: {v500}");
}

#[test]
fn amount_changes_on_the_fly() {
    let mut v = enabled(0.5);
    assert!(v.enabled());
    v.set_amount(0.0, 0.5);
    assert!(!v.enabled());
    v.set_amount(1.0, 0.5);
    assert!(v.enabled());
}

#[test]
fn garbage_in_knobs_does_not_crash() {
    let mut v = enabled(0.5);
    v.set_amount(f32::NAN, f32::INFINITY);
    let s = tone(1000.0, FD, 0.5, 256);
    let mut k = channels_from(&s, &s);
    v.process(&mut k, 256);
    assert!(k.iter().all(|c| c.iter().all(|x| x.is_finite())));
}

#[test]
fn empty_frame_does_not_crash() {
    let mut v = enabled(0.5);
    let mut k: [Vec<f32>; OUTPUTS] = core::array::from_fn(|_| Vec::new());
    v.process(&mut k, 0);
}
