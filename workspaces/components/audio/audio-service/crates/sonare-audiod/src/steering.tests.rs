use super::*;

#[test]
fn empty_text_steers_nothing() {
    let (v, o) = Steering::parse("");
    assert!(v.empty());
    assert_eq!(o, Report::default());
}

#[test]
fn the_application_lists_parse() {
    let (v, o) = Steering::parse("list.video = mpv, vlc , firefox\n");
    assert_eq!(o.complaints, Vec::<String>::new());
    assert_eq!(v.lists.video, vec!["mpv", "vlc", "firefox"]);
}

#[test]
fn a_profile_lands_on_its_content_kind() {
    let (v, o) = Steering::parse("video.Усиление речи = 0.8\nmusic.Виртуализация = 0.5\n");
    assert_eq!(o.complaints, Vec::<String>::new());
    assert_eq!(
        v.corrections(Content::Video),
        vec![("Усиление речи".to_string(), 0.8)]
    );
    assert_eq!(
        v.corrections(Content::Music),
        vec![("Виртуализация".to_string(), 0.5)]
    );
}

#[test]
fn unknown_content_and_silence_are_not_steered() {
    // ⚠️ Наводить наугад хуже, чем не наводить: человек слышит перемену и не
    // может её объяснить.
    let (v, _) = Steering::parse("video.Усиление речи = 0.8\n");
    assert!(v.corrections(Content::Unknown).is_empty());
    assert!(v.corrections(Content::Silence).is_empty());
}

#[test]
fn a_typo_in_a_knob_name_complains() {
    // ⚠️ Ради этого имена сверяются с плагином: молча принятая строка,
    // которая никогда ни к чему не прикладывается, - худший вид ошибки.
    let (v, o) = Steering::parse("video.Усиление реч = 0.8\n");
    assert_eq!(o.accepted, 0);
    assert_eq!(o.complaints.len(), 1);
    assert!(
        o.complaints[0].contains("Усиление реч"),
        "{:?}",
        o.complaints
    );
    assert!(v.empty());
}

#[test]
fn a_derived_value_may_not_be_steered() {
    // ⚠️ Уровень прослушивания служба считает из железа. Дай наведению
    // трогать его - и расчёт заспорит сам с собой.
    let (_, o) = Steering::parse("video.Уровень прослушивания = -20\n");
    assert_eq!(o.accepted, 0);
    assert_eq!(o.complaints.len(), 1);
}

#[test]
fn an_unknown_content_kind_complains() {
    let (_, o) = Steering::parse("кино.Усиление речи = 0.8\n");
    assert_eq!(o.complaints.len(), 1);
}

#[test]
fn a_value_is_clamped_to_the_limits() {
    let (v, _) = Steering::parse("video.Усиление речи = 5\n");
    assert_eq!(
        v.corrections(Content::Video),
        vec![("Усиление речи".to_string(), 1.0)]
    );
}

#[test]
fn a_non_number_complains() {
    let (_, o) = Steering::parse("video.Усиление речи = много\n");
    assert_eq!(o.complaints.len(), 1);
}

#[test]
fn comments_are_skipped() {
    let (v, o) = Steering::parse("# так надо\n\nvideo.Усиление речи = 0.8  # тоже\n");
    assert_eq!(o.complaints, Vec::<String>::new());
    assert_eq!(o.accepted, 1);
    assert_eq!(v.corrections(Content::Video).len(), 1);
}

#[test]
fn a_missing_file_is_not_a_problem() {
    let (v, o) = Steering::read_from(Path::new("/такого/пути/нет/steering.conf"));
    assert!(v.empty());
    assert_eq!(o, Report::default());
}

#[test]
fn example_settings_parse() {
    // ⚠️ Стережёт расхождение примера с разборщиком: каждое имя, которое мы
    // обещаем в поставляемом файле, должно приниматься.
    let sample = include_str!("../tests/fixtures/steering.conf");
    let (v, o) = Steering::parse(sample);
    assert_eq!(
        o.complaints,
        Vec::<String>::new(),
        "поставляемая настройка не разобралась"
    );
    assert!(!v.empty(), "в поставляемой настройке нет ни одного профиля");
}
