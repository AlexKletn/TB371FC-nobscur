use super::*;

#[test]
fn a_snapshot_round_trips() {
    let before = Snapshot {
        bypassed: false,
        steered: true,
        content: "видео".into(),
        values: vec![("Виртуализация".into(), 0.3), ("Полоса 47 Гц".into(), -2.5)],
        steers: vec![("Виртуализация".into(), 0.4), ("Усиление речи".into(), 0.8)],
        presets: vec![
            ("voice".into(), "Голос".into()),
            ("plain".into(), "Плоско".into()),
        ],
    };
    assert_eq!(parse_snapshot(&format_snapshot(&before)), before);
}

#[test]
fn steered_values_never_mix_into_the_desired_ones() {
    // ⚠️ Стережёт главное свойство: то, что подменяет наведение, НЕ должно
    // смешаться с желаемым человеком. Смешайся - и окно правило бы ручку
    // «steers Высота», которой у плагина нет.
    let v = parse_snapshot("bypass off\nВысота = 0.2\nsteers Высота = 0.9\n.\n");
    assert_eq!(v.values, vec![("Высота".to_string(), 0.2)]);
    assert_eq!(v.steers, vec![("Высота".to_string(), 0.9)]);
}

#[test]
fn a_preset_request_parses() {
    assert_eq!(
        Request::parse("preset voice"),
        Ok(Request::Preset("voice".into()))
    );
    assert_eq!(
        Request::parse("preset-save my Моё звучание"),
        Ok(Request::SavePreset {
            name: "my".into(),
            label: "Моё звучание".into()
        })
    );
    // Без имени - не просьба.
    assert_eq!(Request::parse("preset"), Err(ParseError::NoValue));
    assert_eq!(Request::parse("preset-save"), Err(ParseError::NoValue));
}

#[test]
fn simple_requests() {
    assert_eq!(Request::parse("state"), Ok(Request::State));
    assert_eq!(Request::parse("reset"), Ok(Request::Reset));
    assert_eq!(Request::parse("bypass on"), Ok(Request::Bypass(true)));
    assert_eq!(Request::parse("bypass off"), Ok(Request::Bypass(false)));
    assert_eq!(Request::parse("steering on"), Ok(Request::Steering(true)));
    assert_eq!(Request::parse("steering off"), Ok(Request::Steering(false)));
}

#[test]
fn a_name_with_spaces_parses() {
    // ⚠️ Ради этого число и отделяется с конца: «Полоса 47 Гц» - три слова.
    assert_eq!(
        Request::parse("set Полоса 47 Гц -3.5"),
        Ok(Request::Set {
            name: "Полоса 47 Гц".into(),
            value: -3.5
        })
    );
    assert_eq!(
        Request::parse("set Виртуализация 0.7"),
        Ok(Request::Set {
            name: "Виртуализация".into(),
            value: 0.7
        })
    );
}

#[test]
fn extra_whitespace_does_not_matter() {
    assert_eq!(
        Request::parse("  set   Высота    0.5  "),
        Ok(Request::Set {
            name: "Высота".into(),
            value: 0.5
        })
    );
}

#[test]
fn nonsense_does_not_pass_silently() {
    assert_eq!(Request::parse(""), Err(ParseError::Pusto));
    assert_eq!(
        Request::parse("чепуха"),
        Err(ParseError::NeznakomayaProsba("чепуха".into()))
    );
    assert_eq!(Request::parse("set Высота"), Err(ParseError::NoValue));
    assert_eq!(
        Request::parse("set Высота много"),
        Err(ParseError::NotANumber("много".into()))
    );
    assert_eq!(Request::parse("bypass"), Err(ParseError::NoValue));
}

#[test]
fn infinity_is_rejected() {
    assert!(Request::parse("set Высота inf").is_err());
    assert!(Request::parse("set Высота nan").is_err());
}

#[test]
fn a_request_formats_and_parses_back() {
    // ⚠️ Стережёт главное свойство договора: что сложили, то и разберётся.
    // Разойдись эти две стороны - и окно с службой перестали бы понимать
    // друг друга, причём молча.
    let obrazcy = [
        Request::Set {
            name: "Полоса 1313 Гц".into(),
            value: -12.0,
        },
        Request::Set {
            name: "Виртуализация".into(),
            value: 0.75,
        },
        Request::Bypass(true),
        Request::Bypass(false),
        Request::Steering(true),
        Request::Steering(false),
        Request::Reset,
        Request::State,
    ];
    for sample in obrazcy {
        let line = sample.to_string();
        assert_eq!(Request::parse(&line), Ok(sample.clone()), "строка «{line}»");
    }
}

#[test]
fn state_formats_and_parses_back() {
    let values = vec![
        ("Виртуализация".to_string(), 0.5),
        ("Полоса 47 Гц".to_string(), -3.25),
        ("Синтез низа".to_string(), 1.0),
    ];
    let snapshot = format_state(true, &values);
    let (bypass, back) = parse_state(&snapshot);

    assert!(bypass);
    assert_eq!(back, values);
}

#[test]
fn a_snapshot_ends_with_a_dot() {
    let snapshot = format_state(false, &[("Высота".into(), 0.0)]);
    assert!(snapshot.ends_with(".\n"), "выдача: {snapshot:?}");
}

#[test]
fn nothing_is_read_after_the_dot() {
    // Если в поток попало лишнее, оно не должно просочиться в состояние.
    let snapshot = "bypass off\nВысота = 0.5\n.\nВысота = 99\n";
    let (_, values) = parse_state(snapshot);
    assert_eq!(values, vec![("Высота".to_string(), 0.5)]);
}

#[test]
fn an_empty_snapshot_does_not_crash() {
    let (bypass, values) = parse_state("");
    assert!(!bypass);
    assert!(values.is_empty());
}
