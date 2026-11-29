use super::*;

#[test]
fn failed_stage_does_not_count_as_completed() {
    let l10n = Localizer::default();
    let data = ScreenData::new();
    data.set("message", "");
    data.set("detail", "");
    data.set("finished", false);
    let mut progress = InstallationProgress::default();
    assert!(progress.enter("Check and expand F2FS"));
    assert!(!progress.enter("unrecognised output"));
    progress.finish(false);
    progress.publish(&l10n, &data);
    let screen = l10n
        .compile(include_str!("installation.okui"), data.clone())
        .unwrap();
    let failed = format!("{:?}", screen.view());
    assert!(failed.contains("2/6"));
    assert!(failed.contains("install-stage-failed"));

    progress.finish(true);
    progress.publish(&l10n, &data);
    let complete = format!("{:?}", screen.view());
    assert!(complete.contains("6/6"));
    assert!(!complete.contains("install-stage-failed"));
}
