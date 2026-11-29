use super::*;
use std::time::Duration;

#[test]
fn drawer_stays_mounted_until_its_exit_transition_finishes() {
    let now = Instant::now();
    let mounting = Drawer::Mounting(now + MOUNT_DELAY);
    assert!(matches!(mounting.advance(now), Drawer::Mounting(_)));
    assert!(matches!(mounting.advance(now + MOUNT_DELAY), Drawer::Open));
    let closing = Drawer::Closing(now + DISMISS_DELAY);
    assert!(matches!(closing.advance(now), Drawer::Closing(_)));
    assert!(matches!(
        closing.advance(now + DISMISS_DELAY),
        Drawer::Hidden
    ));
}

#[test]
fn demo_scan_and_connect_update_the_selected_network() {
    let setup = WifiSetup::new(
        &std::rc::Rc::new(crate::ui::l10n::Localizer::default()),
        true,
    )
    .expect("Wi-Fi screen");
    let (wake, woken) = mpsc::channel();
    setup.set_waker(Arc::new(move || wake.send(()).is_ok()));
    setup.scan();
    woken
        .recv_timeout(Duration::from_secs(2))
        .expect("scan update");
    assert!(!setup.apply_updates());
    assert_eq!(setup.networks.borrow().len(), 12);

    setup.connect(8);
    assert!(setup.password.is_open());
    setup.submit_password();
    assert!(setup.password.is_open());
    setup.password.edit("Pass1234");
    setup.submit_password();
    assert!(!setup.password.is_open());
    woken
        .recv_timeout(Duration::from_secs(2))
        .expect("connect update");
    assert!(setup.apply_updates());
    assert!(setup.networks.borrow()[8].connected);
    assert!(!setup.networks.borrow()[0].connected);
}

#[test]
fn failed_personal_connection_can_return_to_password_entry() {
    let setup = WifiSetup::new(
        &std::rc::Rc::new(crate::ui::l10n::Localizer::default()),
        true,
    )
    .expect("Wi-Fi screen");
    let network = AccessPoint::demo().remove(2);
    assert!(network.known);
    setup
        .send
        .send(Update::Connected(
            network,
            Err(ConnectError::Failed("Test failure".into())),
        ))
        .expect("failure update");
    assert!(!setup.apply_updates());
    assert!(matches!(*setup.attempt.borrow(), Some(Attempt::Failed(..))));
    setup.retry();
    assert!(setup.password.is_open());
    assert!(setup.attempt.borrow().is_none());
}

#[test]
fn saved_personal_network_connects_without_opening_password() {
    let setup = WifiSetup::new(
        &std::rc::Rc::new(crate::ui::l10n::Localizer::default()),
        true,
    )
    .expect("Wi-Fi screen");
    let (wake, woken) = mpsc::channel();
    setup.set_waker(Arc::new(move || wake.send(()).is_ok()));
    setup.networks.replace(AccessPoint::demo());
    assert!(setup.networks.borrow()[2].known);

    setup.connect(2);
    assert!(!setup.password.is_open());
    woken
        .recv_timeout(Duration::from_secs(2))
        .expect("connect update");
    assert!(setup.apply_updates());
    assert_eq!(setup.connected_name().as_deref(), Some("Tablet Lab"));
}

#[test]
fn iwd_request_for_credentials_opens_password() {
    let setup = WifiSetup::new(
        &std::rc::Rc::new(crate::ui::l10n::Localizer::default()),
        true,
    )
    .expect("Wi-Fi screen");
    let network = AccessPoint::demo().remove(2);
    setup.attempt.replace(Some(Attempt::Connecting));

    setup
        .send
        .send(Update::Connected(
            network,
            Err(ConnectError::PasswordRequired),
        ))
        .expect("credentials update");

    assert!(!setup.apply_updates());
    assert!(setup.password.is_open());
    assert!(setup.attempt.borrow().is_none());
}
