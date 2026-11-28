use super::*;

#[test]
fn empty_text_gives_no_presets() {
    let (p, r) = Presets::parse("");
    assert!(p.is_empty());
    assert_eq!(r, Report::default());
}

#[test]
fn a_preset_parses_with_its_label() {
    let (p, r) = Presets::parse("label.voice = Голос\nvoice.Полоса 2250 Гц = 3\n");
    assert_eq!(r.complaints, Vec::<String>::new());
    assert_eq!(p.list(), vec![("voice".to_string(), "Голос".to_string())]);
    assert_eq!(p.values("voice"), vec![("Полоса 2250 Гц".to_string(), 3.0)]);
}

#[test]
fn a_preset_without_a_label_shows_its_name() {
    let (p, _) = Presets::parse("plain.Полоса 47 Гц = 0\n");
    assert_eq!(p.list(), vec![("plain".to_string(), "plain".to_string())]);
}

#[test]
fn a_curve_lands_on_our_grid() {
    // ⚠️ Ради этого всё и затевалось: канонические пресеты заданы на другой
    // сетке, и переписать их нельзя - только пересадить.
    let (p, r) = Presets::parse("curve.probe = 60:6, 1000:0, 16000:-6\n");
    assert_eq!(r.complaints, Vec::<String>::new());

    let values: BTreeMap<String, f32> = p.values("probe").into_iter().collect();
    assert_eq!(
        values.len(),
        ports::BAND_NAMES.len(),
        "заполнены не все полосы"
    );
    assert!(
        (values["Полоса 47 Гц"] - 6.0).abs() < 0.01,
        "ниже первой точки не ровно"
    );
    assert!(
        (values["Полоса 1031 Гц"]).abs() < 0.1,
        "на самой точке промах"
    );
    let between = values["Полоса 234 Гц"];
    assert!(
        between > 0.0 && between < 6.0,
        "между точками вышло {between}"
    );
}

#[test]
fn beyond_the_ends_the_curve_is_flat() {
    // ⚠️ Ровно, а не продолжением наклона: наша сетка идёт до 19688 Гц, а
    // канонические пресеты кончаются на 16000.
    let (p, _) = Presets::parse("curve.probe = 1000:0, 16000:-6\n");
    let values: BTreeMap<String, f32> = p.values("probe").into_iter().collect();
    assert!(
        (values["Полоса 19688 Гц"] + 6.0).abs() < 0.01,
        "верх уехал за крайнюю точку"
    );
    assert!(
        (values["Полоса 47 Гц"]).abs() < 0.01,
        "низ уехал за крайнюю точку"
    );
}

#[test]
fn a_curve_is_clamped_to_the_limits() {
    let (p, _) = Presets::parse("curve.probe = 1000:99\n");
    let values: BTreeMap<String, f32> = p.values("probe").into_iter().collect();
    assert_eq!(values["Полоса 1031 Гц"], ports::BAND_LIMIT);
}

#[test]
fn a_broken_curve_complains() {
    for bad in [
        "curve.probe = чепуха\n",
        "curve.probe = 60\n",
        "curve.probe =\n",
    ] {
        let (_, r) = Presets::parse(bad);
        assert_eq!(r.complaints.len(), 1, "не пожаловались на «{bad}»");
    }
}

#[test]
fn points_may_be_written_in_any_order() {
    let (a, _) = Presets::parse("curve.probe = 60:6, 16000:-6\n");
    let (b, _) = Presets::parse("curve.probe = 16000:-6, 60:6\n");
    assert_eq!(a.values("probe"), b.values("probe"));
}

#[test]
fn a_typo_in_a_knob_name_complains() {
    // ⚠️ Ради этого имена и сверяются с плагином: молча принятая строка,
    // которая никогда ни к чему не прикладывается, - худший вид ошибки.
    let (p, r) = Presets::parse("voice.Полоса 2000 Гц = 3\n");
    assert_eq!(r.accepted, 0);
    assert_eq!(r.complaints.len(), 1);
    assert!(r.complaints[0].contains("2000"), "{:?}", r.complaints);
    assert!(p.is_empty());
}

#[test]
fn a_derived_value_may_not_be_preset() {
    let (_, r) = Presets::parse("voice.Уровень прослушивания = -20\n");
    assert_eq!(r.accepted, 0);
    assert_eq!(r.complaints.len(), 1);
}

#[test]
fn values_are_clamped_to_the_limits() {
    let (p, _) = Presets::parse("loud.Полоса 47 Гц = 99\n");
    assert_eq!(p.values("loud"), vec![("Полоса 47 Гц".to_string(), 12.0)]);
}

#[test]
fn a_non_number_complains() {
    let (_, r) = Presets::parse("voice.Полоса 47 Гц = много\n");
    assert_eq!(r.complaints.len(), 1);
}

#[test]
fn an_unknown_preset_yields_nothing() {
    let (p, _) = Presets::parse("voice.Полоса 47 Гц = 3\n");
    assert!(p.values("нет такого").is_empty());
    assert!(!p.contains("нет такого"));
}

#[test]
fn comments_are_skipped() {
    let (p, r) = Presets::parse("# так надо\n\nvoice.Полоса 47 Гц = 3  # и это\n");
    assert_eq!(r.complaints, Vec::<String>::new());
    assert_eq!(p.values("voice").len(), 1);
}

#[test]
fn a_missing_file_is_not_a_problem() {
    let (p, r) = Presets::read_from(Path::new("/такого/пути/нет/presets.conf"));
    assert!(p.is_empty());
    assert_eq!(r, Report::default());
}

#[test]
fn formatting_round_trips() {
    // ⚠️ Стережёт сохранение: то, что мы записали, должно прочитаться назад.
    // Иначе `preset save` тихо портил бы файл человека.
    let (before, _) =
        Presets::parse("label.voice = Голос\nvoice.Полоса 2250 Гц = 3\nplain.Полоса 47 Гц = 0\n");
    let (after, r) = Presets::parse(&before.format());
    assert_eq!(r.complaints, Vec::<String>::new());
    assert_eq!(after, before);
}

#[test]
fn example_preset_fills_all_bands() {
    // ⚠️ Пресет, заполняющий только часть полос, оставил бы остальные от
    // прежнего - и звучал бы по-разному в зависимости от того, что было до.
    let sample = include_str!("../tests/fixtures/presets.conf");
    let (p, _) = Presets::parse(sample);
    for (name, label) in p.list() {
        let values: BTreeMap<String, f32> = p.values(&name).into_iter().collect();
        for band in ports::BAND_NAMES {
            assert!(values.contains_key(band), "у «{label}» нет полосы {band}");
        }
    }
}

#[test]
fn flat_example_has_no_low_band_boost() {
    // ⚠️ Ниже ~200 Гц эти излучатели не играют вовсе: подъём там не даст ни
    // децибела слышимого низа, зато съест запас и загонит их в искажения.
    //
    // ⚠️ Поймано на готовых кривых, а не придумано: правило «за крайней
    // точкой ровно» продлевало подъём с 200 Гц вниз до 47 Гц, и у «Рока»
    // на самой нижней полосе стояло +6.
    let sample = include_str!("../tests/fixtures/presets.conf");
    let (p, _) = Presets::parse(sample);
    for (name, label) in p.list() {
        let values: BTreeMap<String, f32> = p.values(&name).into_iter().collect();
        for band in ["Полоса 47 Гц", "Полоса 141 Гц"] {
            let gain = values.get(band).copied().unwrap_or(0.0);
            assert!(gain <= 0.01, "«{label}» поднимает {band} на {gain} дБ");
        }
    }
}

#[test]
fn example_presets_parse() {
    // ⚠️ Стережёт расхождение поставляемого файла с разборщиком.
    let sample = include_str!("../tests/fixtures/presets.conf");
    let (p, r) = Presets::parse(sample);
    assert_eq!(
        r.complaints,
        Vec::<String>::new(),
        "поставляемые пресеты не разобрались"
    );
    assert!(!p.is_empty(), "в поставляемом файле нет ни одного пресета");
    assert!(
        p.contains("plain"),
        "нет пресета «плоско» - ему быть обязательно"
    );
}
