use super::*;

/// Снято с натуры: `pw-cli ls Node`.
const NODE_LIST: &str = r#"
 		factory.id = "11"
 		node.name = "Freewheel-Driver"
	id 37, type PipeWire:Interface:Node/3
 		object.serial = "37"
 		node.description = "Обработка для четырёх динамиков"
 		node.name = "sonare"
	id 38, type PipeWire:Interface:Node/3
 		node.name = "sonare_output"
"#;

/// Снято с натуры: `pw-cli e 37 Props`.
const PROPS: &str = r#"
        String "spatial:Предусиление"
        Float 0.000000
        String "spatial:Синтез низа"
        Bool false
        String "spatial:Низ уровень"
        Float -3.500000
        String "spatial:Виртуализация"
        Float 0.700000
        String "spatial:Поворот"
        Int 2
        String "spatial:Полоса 47 Гц"
        Float 0.000000
"#;

#[test]
fn the_node_id_is_found_by_name() {
    assert_eq!(parse_node_id(NODE_LIST, "sonare"), Some(37));
    assert_eq!(parse_node_id(NODE_LIST, "sonare_output"), Some(38));
}

#[test]
fn an_exact_name_match_not_a_prefix() {
    // ⚠️ Стережёт настоящую ловушку: имена узлов различаются приставкой, и
    // «начинается с» отдало бы выход вместо приёмника. На этом мы уже
    // теряли вечер - тогда громкость ушла не на тот узел.
    let tolko_output = "\tid 99, type X\n \t\tnode.name = \"sonare_output\"\n";
    assert_eq!(parse_node_id(tolko_output, "sonare"), None);
}

#[test]
fn an_unknown_name_yields_nothing() {
    assert_eq!(parse_node_id(NODE_LIST, "чего-то-нет"), None);
    assert_eq!(parse_node_id("", "sonare"), None);
}

/// Снято с натуры на планшете, `pw-cli ls Node` во время воспроизведения.
const NODES: &str = r#"
	id 37, type PipeWire:Interface:Node/3
 		media.class = "Audio/Sink"
 		node.name = "sonare"
	id 38, type PipeWire:Interface:Node/3
 		media.class = "Stream/Output/Audio"
 		node.name = "sonare_output"
	id 76, type PipeWire:Interface:Node/3
 		application.name = "pw-play"
 		media.class = "Stream/Output/Audio"
 		media.role = "Music"
 		node.name = "pw-play"
	id 53, type PipeWire:Interface:Node/3
 		media.class = "Audio/Sink"
 		node.name = "alsa_output.platform-sound.HiFi__Speaker__sink"
"#;

#[test]
fn streams_parse_and_our_own_is_dropped() {
    // ⚠️ Стережёт главную ловушку: у нашего же выхода класс тоже
    // `Stream/Output/Audio`. Не отбрось мы его - наведение видело бы поток
    // всегда, даже в полной тишине.
    let p = parse_streams(NODES, "sonare");
    assert_eq!(p.len(), 1, "разобрано лишнее: {p:?}");
    assert_eq!(p[0].0, 76);
    assert_eq!(p[0].1.application, "pw-play");
    assert_eq!(p[0].1.role, "Music");
    // Состояние в этом выводе не приходит - его спрашивают отдельно.
    assert!(!p[0].1.playing);
}

#[test]
fn the_node_state_parses() {
    assert!(parse_playing("\tstate: \"running\"\n"));
    // ⚠️ Со звёздочкой - именно так `pw-cli` и отдаёт изменившееся поле.
    assert!(parse_playing("*\tstate: \"running\"\n"));
    assert!(!parse_playing("*\tstate: \"suspended\"\n"));
    assert!(!parse_playing("нет такой строки"));
}

#[test]
fn a_decimal_comma_is_understood() {
    // ⚠️ Стережёт возврат той самой беды: под русской локалью `pw-cli`
    // печатает «Float 0,570000», и разбор отказывал молча - а сверка потом
    // сутками переписывала ручки, объявляя расхождение.
    let z = parse_values("        String \"spatial:Виртуализация\"\n        Float 0,570000\n");
    assert_eq!(z.get("Виртуализация"), Some(&0.57));
}

#[test]
fn values_of_every_kind_parse() {
    let z = parse_values(PROPS);
    assert_eq!(z.get("Предусиление"), Some(&0.0));
    assert_eq!(z.get("Синтез низа"), Some(&0.0), "Bool false - это ноль");
    assert_eq!(z.get("Низ уровень"), Some(&-3.5), "дробные и отрицательные");
    assert_eq!(z.get("Виртуализация"), Some(&0.7));
    assert_eq!(z.get("Поворот"), Some(&2.0), "Int");
    assert_eq!(z.get("Полоса 47 Гц"), Some(&0.0), "пробелы в имени");
}

#[test]
fn foreign_props_do_not_get_in() {
    // У узла есть и свои свойства PipeWire - их брать не надо.
    let smes = "        String \"volume\"\n        Float 1.0\n";
    assert!(parse_values(smes).is_empty());
}

#[test]
fn a_truncated_name_does_not_crash() {
    assert!(parse_values("        String \"spatial:Высота\"\n").is_empty());
}

#[test]
fn bypass_parses_and_only_for_our_node() {
    let output = "Found \"filters\" metadata 45\n\
                     update: id:37 key:'filter.smart.disabled' value:'true' type:'(null)'\n";
    assert!(parse_bypass(output, 37));
    assert!(!parse_bypass(output, 38), "чужой узел не наш");

    let vyklyucheno = output.replace("'true'", "'false'");
    assert!(!parse_bypass(&vyklyucheno, 37));
    assert!(!parse_bypass("Found \"filters\" metadata 45\n", 37));
}

#[test]
fn the_level_in_decibels_parses() {
    let output = "  Mono: Playback 157 [62%] [-49.00dB] [on]\n";
    assert_eq!(parse_level(output), Some(-49.0));

    let gromko = "  Mono: Playback 255 [100%] [0.00dB] [on]\n";
    assert_eq!(parse_level(gromko), Some(0.0));

    assert_eq!(parse_level("ничего похожего"), None);
}

#[test]
fn the_volume_is_taken_from_the_last_line() {
    let output = "Simple mixer control 'Speaker',0\n  \
                     Capabilities: pvolume\n  \
                     Limits: Playback 0 - 255\n  \
                     Mono: Playback 157 [62%] [-49.00dB] [on]\n";
    let g = parse_volume(output).unwrap();
    assert!(g.contains("-49.00dB"), "{g}");
    assert!(parse_volume("ничего похожего").is_none());
}
