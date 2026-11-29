use super::*;

#[test]
fn edits_update_the_native_field_and_validate_the_passphrase() {
    let dialog =
        WifiPassword::new(&crate::ui::l10n::Localizer::default()).expect("password screen");
    dialog.open(AccessPoint::demo().remove(0));
    dialog.edit("short");
    assert!(dialog.take().is_none());
    dialog.edit(&"x".repeat(64));
    assert!(dialog.take().is_none());
    dialog.edit("пароль123");
    assert_eq!(dialog.data.get("password"), Some("пароль123".into()));
    let (_, password) = dialog.take().expect("valid passphrase");
    assert_eq!(password.as_str(), "пароль123");
    assert_eq!(dialog.data.get("password"), Some("".into()));
}

#[test]
fn closing_the_password_dialog_hides_the_keyboard() {
    let dialog =
        WifiPassword::new(&crate::ui::l10n::Localizer::default()).expect("password screen");
    dialog.open(AccessPoint::demo().remove(0));
    assert!(dialog.keyboard.view().is_none());
    dialog.keyboard.show();
    assert!(dialog.keyboard.view().is_some());
    dialog.cancel();
    assert!(dialog.keyboard.view().is_none());
}
