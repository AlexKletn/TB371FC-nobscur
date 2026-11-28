use super::*;

fn stream(role: &str, application: &str) -> Stream {
    Stream {
        role: role.into(),
        application: application.into(),
        playing: true,
    }
}

#[test]
fn no_streams_means_silence() {
    assert_eq!(detect(&[], &AppLists::default()), Content::Silence);
}

#[test]
fn a_stream_that_is_not_playing_does_not_count() {
    // ⚠️ Приостановленный проигрыватель висит в списке узлов часами. Считай
    // мы его - наведение застряло бы в «музыке» до перезагрузки.
    let mut p = stream("Music", "pw-play");
    p.playing = false;
    assert_eq!(detect(&[p], &AppLists::default()), Content::Silence);
}

#[test]
fn the_role_is_recognised() {
    let s = AppLists::default();
    assert_eq!(detect(&[stream("Music", "x")], &s), Content::Music);
    assert_eq!(detect(&[stream("Movie", "x")], &s), Content::Video);
    assert_eq!(detect(&[stream("Video", "x")], &s), Content::Video);
    assert_eq!(detect(&[stream("Game", "x")], &s), Content::Video);
    assert_eq!(detect(&[stream("Communication", "x")], &s), Content::Speech);
}

#[test]
fn pw_play_reports_music() {
    // ⚠️ Снято с натуры на планшете: `pw-play` сам выставляет эту роль.
    assert_eq!(
        detect(&[stream("Music", "pw-play")], &AppLists::default()),
        Content::Music
    );
}

#[test]
fn an_application_name_from_the_list() {
    let s = AppLists {
        video: vec!["mpv".into()],
        ..AppLists::default()
    };
    assert_eq!(detect(&[stream("", "mpv")], &s), Content::Video);
    // Совпадение по части имени и без оглядки на разницу прописных.
    assert_eq!(
        detect(&[stream("", "MPV Media Player")], &s),
        Content::Video
    );
}

#[test]
fn the_role_outranks_the_list() {
    // ⚠️ Роль выставляет само приложение о СЕБЕ и о нынешнем потоке, а список -
    // наша догадка о приложении вообще. Один браузер играет и музыку, и кино.
    let s = AppLists {
        music: vec!["firefox".into()],
        ..AppLists::default()
    };
    assert_eq!(detect(&[stream("Movie", "firefox")], &s), Content::Video);
}

#[test]
fn playing_but_we_do_not_know_what() {
    let s = AppLists::default();
    assert_eq!(detect(&[stream("", "нечто")], &s), Content::Unknown);
    assert!(!Content::Unknown.can_steer());
}

#[test]
fn notifications_change_nothing() {
    // ⚠️ Звонок поверх музыки не должен переключать обработку.
    let s = AppLists::default();
    let together = [stream("Music", "плеер"), stream("Event", "оболочка")];
    assert_eq!(detect(&together, &s), Content::Music);
    // И сам по себе тоже не считается.
    assert_eq!(detect(&[stream("Event", "оболочка")], &s), Content::Unknown);
}

#[test]
fn speech_outranks_everything() {
    let s = AppLists::default();
    let together = [
        stream("Music", "плеер"),
        stream("Communication", "звонилка"),
    ];
    assert_eq!(detect(&together, &s), Content::Speech);
}

#[test]
fn video_outranks_music() {
    let s = AppLists::default();
    let together = [stream("Music", "плеер"), stream("Movie", "кино")];
    assert_eq!(detect(&together, &s), Content::Video);
}

#[test]
fn names_round_trip() {
    for v in [
        Content::Silence,
        Content::Unknown,
        Content::Music,
        Content::Video,
        Content::Speech,
    ] {
        assert_eq!(Content::by_name(v.name()), Some(v));
    }
    assert_eq!(Content::by_name("чепуха"), None);
}
