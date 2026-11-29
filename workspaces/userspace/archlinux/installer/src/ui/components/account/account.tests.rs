use super::*;

#[test]
fn password_is_optional_and_has_no_complexity_check() {
    let account = Account::new(&Localizer::default()).unwrap();
    assert!(account.summary().is_none());
    account.edit("username", "alex");
    let expected = Some(("alex".into(), "tb371fc".into()));
    assert_eq!(account.summary(), expected);
    account.edit("account_password", "1");
    assert_eq!(account.summary(), expected);
    account.edit("hostname", "-tablet");
    assert!(account.summary().is_none());
    account.edit("hostname", "tablet");
    account.edit("username", "root");
    assert!(account.summary().is_none());
}
