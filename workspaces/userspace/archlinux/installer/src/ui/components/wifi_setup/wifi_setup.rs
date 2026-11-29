use crate::ui::l10n::Localizer;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use obscur_kit::{
    OkuiScreen, ScreenData, ScreenError, ScreenRow,
    interaction::focus::FOCUS_TRAP,
    view::view::{View, ViewFragment, ViewProperty, ViewValue},
};

use super::{
    super::wifi_password::WifiPassword,
    drawer::{DISMISS_DELAY, Drawer, MOUNT_DELAY},
};
use crate::wifi::{self, AccessPoint, ConnectError};
use zeroize::Zeroizing;

#[cfg(test)]
#[path = "wifi_setup.tests.rs"]
mod tests;

type Wake = dyn Fn() -> bool + Send + Sync;
type ResultSender = mpsc::Sender<Update>;

enum Update {
    Scanned(Result<Vec<AccessPoint>, String>),
    Connected(AccessPoint, Result<(), ConnectError>),
}

enum Attempt {
    Connecting,
    Failed(AccessPoint, ConnectError),
}

pub(crate) struct WifiSetup {
    screen: OkuiScreen,
    progress: OkuiScreen,
    failure: OkuiScreen,
    attempt: RefCell<Option<Attempt>>,
    pub password: WifiPassword,
    data: ScreenData,
    l10n: Rc<Localizer>,
    message: RefCell<(&'static str, Option<String>)>,
    networks: RefCell<Vec<AccessPoint>>,
    busy: Cell<bool>,
    drawer: Cell<Drawer>,
    demo: bool,
    send: ResultSender,
    updates: mpsc::Receiver<Update>,
    wake: RefCell<Option<Arc<Wake>>>,
}

impl WifiSetup {
    pub fn new(l10n: &Rc<Localizer>, demo: bool) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        data.set("busy", false);
        data.set("overlay_class", "wifi-overlay wifi-network-overlay");
        data.set("surface_role", "dialog");
        data.set("surface_modal", true);
        data.set("close_label", l10n.text("done"));
        data.set("message", l10n.text("wifi-choose"));
        data.set_rows("networks", Arc::<[ScreenRow]>::from([]));
        let screen = l10n.compile(include_str!("wifi_setup.okui"), data.clone())?;
        data.set("attempt_network", "");
        data.set("attempt_error", "");
        let progress = l10n.compile(include_str!("wifi_progress.okui"), data.clone())?;
        let failure = l10n.compile(include_str!("wifi_failure.okui"), data.clone())?;
        let (send, updates) = mpsc::channel();
        Ok(Self {
            screen,
            progress,
            failure,
            attempt: RefCell::new(None),
            password: WifiPassword::new(l10n)?,
            data,
            l10n: Rc::clone(l10n),
            message: RefCell::new(("wifi-choose", None)),
            demo,
            send,
            updates,
            busy: Cell::new(false),
            drawer: Cell::default(),
            networks: RefCell::new(Vec::new()),
            wake: RefCell::new(None),
        })
    }

    pub fn set_waker(&self, wake: Arc<Wake>) {
        self.wake.replace(Some(wake));
    }

    pub fn open(&self) {
        let state = match self.drawer.get() {
            Drawer::Hidden => {
                let deadline = Instant::now() + MOUNT_DELAY;
                self.wake_after(MOUNT_DELAY);
                Drawer::Mounting(deadline)
            }
            Drawer::Closing(_) => Drawer::Open,
            state => state,
        };
        self.drawer.set(state);
        self.scan();
    }

    pub fn close(&self) {
        match self.drawer.get() {
            Drawer::Open => {
                self.drawer
                    .set(Drawer::Closing(Instant::now() + DISMISS_DELAY));
                self.wake_after(DISMISS_DELAY);
            }
            Drawer::Mounting(_) => self.drawer.set(Drawer::Hidden),
            Drawer::Closing(_) | Drawer::Hidden => {}
        }
        self.password.cancel();
    }

    pub fn overlay(&self) -> Option<View> {
        let state = self.drawer.get().advance(Instant::now());
        self.drawer.set(state);
        if matches!(state, Drawer::Hidden) {
            return None;
        }
        self.data.set("surface_role", "dialog");
        self.data.set("surface_modal", true);
        self.data.set("close_label", self.l10n.text("done"));
        self.data.set(
            "overlay_class",
            if matches!(state, Drawer::Open) {
                "wifi-overlay wifi-network-overlay wifi-network-open"
            } else {
                "wifi-overlay wifi-network-overlay"
            },
        );
        Some(self.view())
    }

    pub fn installation_view(&self) -> View {
        self.data.set("overlay_class", "wifi-installation");
        self.data.set("surface_role", "region");
        self.data.set("surface_modal", false);
        self.data.set("close_label", self.l10n.text("back"));
        self.password
            .view()
            .map_or_else(|| self.network_view(), Self::trap_focus)
    }

    fn wake_after(&self, delay: Duration) {
        if let Some(wake) = self.wake.borrow().clone() {
            thread::spawn(move || {
                thread::sleep(delay);
                wake();
            });
        }
    }

    pub fn view(&self) -> View {
        Self::trap_focus(self.password.view().unwrap_or_else(|| self.network_view()))
    }

    fn network_view(&self) -> View {
        match self.attempt.borrow().as_ref() {
            Some(Attempt::Connecting) => self.progress.view(),
            Some(Attempt::Failed(_, error)) => {
                let message = match error {
                    ConnectError::UnsupportedAuthentication => {
                        self.l10n.text("wifi-auth-unsupported")
                    }
                    ConnectError::Failed(detail) => {
                        self.l10n.with_value("wifi-connection-error", detail)
                    }
                    ConnectError::PasswordRequired => {
                        unreachable!("handled before showing failure")
                    }
                };
                self.data.set("attempt_error", message);
                self.failure.view()
            }
            None => self.screen.view(),
        }
    }

    pub fn is_connecting(&self) -> bool {
        matches!(*self.attempt.borrow(), Some(Attempt::Connecting))
    }

    pub fn dismiss_failure(&self) {
        if matches!(*self.attempt.borrow(), Some(Attempt::Failed(..))) {
            self.attempt.take();
        }
    }

    pub fn retry(&self) {
        let network = match self.attempt.borrow().as_ref() {
            Some(Attempt::Failed(network, _)) => network.clone(),
            _ => return,
        };
        self.attempt.take();
        if network.security == "psk" {
            self.password.open(network);
        } else {
            self.connect_network(network);
        }
    }

    fn trap_focus(view: View) -> View {
        let roots = view
            .into_fragment()
            .into_nodes()
            .into_iter()
            .map(|node| node.with_prop(ViewProperty::new(FOCUS_TRAP, true.into())))
            .collect();
        View::from_fragment(ViewFragment::from_nodes(roots))
    }

    pub fn scan(&self) {
        if self.busy.get() {
            return;
        }
        let existing = self.networks.borrow();
        if self.demo && !existing.is_empty() {
            self.set_message("wifi-choose", None);
            return;
        }
        self.set_busy(true);
        self.set_message("wifi-searching", None);
        let demo = self.demo;
        self.run(move || {
            Update::Scanned(if demo {
                Ok(AccessPoint::demo())
            } else {
                wifi::scan()
            })
        });
    }

    pub fn connect(&self, index: usize) {
        if self.busy.get() {
            return;
        }
        let Some(network) = self.networks.borrow().get(index).cloned() else {
            return;
        };
        self.connect_network(network);
    }

    fn connect_network(&self, network: AccessPoint) {
        if network.connected {
            self.set_message("wifi-already", Some(network.name));
            return;
        }
        if network.security == "psk" && !network.known {
            self.password.open(network);
            return;
        }
        self.begin_connection(network, None);
    }

    pub fn submit_password(&self) {
        if let Some((network, passphrase)) = self.password.take() {
            self.begin_connection(network, Some(passphrase));
        }
    }

    fn begin_connection(&self, network: AccessPoint, passphrase: Option<Zeroizing<String>>) {
        self.set_busy(true);
        self.data.set("attempt_network", network.name.as_str());
        self.attempt.replace(Some(Attempt::Connecting));
        let demo = self.demo;
        self.run(move || {
            let result = if !matches!(network.security.as_str(), "open" | "psk") {
                Err(ConnectError::UnsupportedAuthentication)
            } else if demo {
                thread::sleep(Duration::from_millis(500));
                Ok(())
            } else {
                wifi::connect(&network, passphrase)
            };
            Update::Connected(network, result)
        });
    }

    pub fn connected_name(&self) -> Option<String> {
        self.networks
            .borrow()
            .iter()
            .find(|network| network.connected)
            .map(|network| network.name.clone())
    }

    pub fn apply_updates(&self) -> bool {
        let mut connected = false;
        for update in self.updates.try_iter() {
            self.set_busy(false);
            match update {
                Update::Scanned(Ok(networks)) => {
                    let message = if networks.is_empty() {
                        "wifi-no-networks"
                    } else {
                        "wifi-choose"
                    };
                    self.networks.replace(networks);
                    self.set_message(message, None);
                    self.publish_rows();
                }
                Update::Connected(selected, Ok(())) => {
                    self.attempt.take();
                    for network in self.networks.borrow_mut().iter_mut() {
                        network.connected = network.id == selected.id;
                        if network.connected {
                            network.known = true;
                            self.set_message("wifi-joined", Some(network.name.clone()));
                        }
                    }
                    self.publish_rows();
                    connected = true;
                }
                Update::Connected(network, Err(ConnectError::PasswordRequired)) => {
                    self.attempt.take();
                    self.password.open(network);
                }
                Update::Connected(network, Err(error)) => {
                    self.attempt.replace(Some(Attempt::Failed(network, error)));
                }
                Update::Scanned(Err(error)) => {
                    self.set_message("wifi-scan-error", Some(error));
                }
            }
        }
        connected
    }

    fn set_busy(&self, busy: bool) {
        self.busy.set(busy);
        self.data.set("busy", busy);
    }

    pub fn refresh_language(&self) {
        self.publish_message();
        self.publish_rows();
    }

    fn set_message(&self, key: &'static str, value: Option<String>) {
        self.message.replace((key, value));
        self.publish_message();
    }

    fn publish_message(&self) {
        let (key, value) = &*self.message.borrow();
        self.data.set(
            "message",
            match value {
                Some(value) => self.l10n.with_value(key, value),
                None => self.l10n.text(key),
            },
        );
    }

    fn publish_rows(&self) {
        let rows = self
            .networks
            .borrow()
            .iter()
            .enumerate()
            .map(|(index, network)| {
                let detail = match (network.connected, network.security.as_str()) {
                    (true, _) => "wifi-row-connected",
                    (_, "open") => "wifi-row-open",
                    (_, "psk") if network.known => "wifi-row-saved",
                    (_, "psk") => "wifi-row-password",
                    _ => "wifi-row-special",
                };
                let signal = match network.signal_mbm {
                    -6000.. => "wifi-signal-strong",
                    -7500..=-6001 => "wifi-signal-medium",
                    _ => "wifi-signal-weak",
                };
                [
                    ("signal".into(), ViewValue::from(self.l10n.text(signal))),
                    ("key".into(), ViewValue::from(network.id.as_str())),
                    (
                        "class".into(),
                        ViewValue::from(if network.connected {
                            "wifi-row wifi-row-connected"
                        } else {
                            "wifi-row"
                        }),
                    ),
                    (
                        "target".into(),
                        ViewValue::from(format!("wifi-network-{index}")),
                    ),
                    ("name".into(), ViewValue::from(network.name.as_str())),
                    ("detail".into(), ViewValue::from(self.l10n.text(detail))),
                ]
                .into_iter()
                .collect::<ScreenRow>()
            })
            .collect::<Vec<_>>();
        self.data.set_rows("networks", rows);
    }

    fn run(&self, job: impl FnOnce() -> Update + Send + 'static) {
        let send = self.send.clone();
        let wake = self.wake.borrow().clone();
        thread::spawn(move || {
            if send.send(job()).is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }
}
