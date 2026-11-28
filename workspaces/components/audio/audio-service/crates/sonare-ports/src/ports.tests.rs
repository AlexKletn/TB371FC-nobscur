use super::*;
use sonare_ladspa::Kind;

#[test]
fn there_are_as_many_band_names_as_bands() {
    assert_eq!(BAND_NAMES.len(), GRID.len());
}

#[test]
fn band_names_match_the_grid() {
    // ⚠️ Стережёт расхождение имени и частоты: ручка, подписанная не своей
    // частотой, - худший вид ошибки, её не видно, пока не начнёшь мерить.
    for (name, frequency) in BAND_NAMES.iter().zip(&GRID) {
        let expected = format!("Полоса {} Гц", *frequency as u32);
        assert_eq!(*name, expected);
    }
}

#[test]
fn the_descriptor_passes_the_check() {
    assert_eq!(descriptor().check(), Ok(()));
}

#[test]
fn port_indices_match_the_declared_ones() {
    let o = descriptor();
    assert_eq!(o.ports.len(), TOTAL);
    assert_eq!(o.indices(Kind::AudioIn), vec![INPUT_L, INPUT_R]);
    assert_eq!(o.indices(Kind::AudioOut), OUTPUTS.to_vec());
}

#[test]
fn there_are_exactly_four_outputs() {
    assert_eq!(OUTPUTS.len(), sonare_dsp::OUTPUTS);
}

#[test]
fn new_knobs_are_appended_at_the_end() {
    let o = descriptor();
    assert_eq!(o.ports[HEIGHT].name, "Высота");
    assert_eq!(o.ports[LOUDNESS].name, "Равногромкость");
    assert_eq!(o.ports[LEVEL].name, "Уровень прослушивания");
    assert_eq!(o.ports[IEQ].name, "Сведение к цели");
    assert_eq!(o.ports[SPEECH].name, "Усиление речи");
    assert_eq!(o.ports[DUCKING].name, "Приглушение прочего");
    assert_eq!(o.ports[BASS_BOOST].name, "Подъём низа");
    assert_eq!(o.ports[SHUFFLER].name, "Разнос низа");
    assert_eq!(SHUFFLER, TOTAL - 1, "последняя добавлена в конец");
}

#[test]
fn derived_values_exist_among_the_ports() {
    // ⚠️ Стережёт расхождение: служба задаёт эти величины по имени, и если
    // имя разойдётся с портом, она будет писать в никуда - молча.
    let o = descriptor();
    for name in DERIVED {
        assert!(o.ports.iter().any(|p| p.name == name), "нет порта «{name}»");
    }
}

#[test]
fn no_angle_among_the_knobs() {
    // ⚠️ Стережёт разделение: померенное живёт в настройке, а не в ручках.
    let o = descriptor();
    assert!(
        !o.ports.iter().any(|p| p.name.contains("Угол")),
        "угол вернулся в ручки - это второй источник истины"
    );
}

#[test]
fn knobs_come_after_the_audio_ports() {
    let o = descriptor();
    let control = o.indices(Kind::Control);
    assert_eq!(control.first(), Some(&PREGAIN));
    assert_eq!(control.last(), Some(&(TOTAL - 1)));
}

#[test]
fn port_names_contain_no_colons_or_commas() {
    // ⚠️ Стережёт настройку filter-chain: там порт называют как `узел:порт`,
    // и двоеточие внутри имени сделало бы ссылку неразбираемой.
    for p in descriptor().ports {
        assert!(!p.name.contains(':'), "в имени «{}» двоеточие", p.name);
        assert!(!p.name.contains(','), "в имени «{}» запятая", p.name);
    }
}

#[test]
fn port_names_are_unique() {
    let o = descriptor();
    let mut names: Vec<&str> = o.ports.iter().map(|p| p.name).collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before, "есть одинаковые имена портов");
}
