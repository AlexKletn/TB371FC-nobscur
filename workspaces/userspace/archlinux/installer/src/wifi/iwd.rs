use std::{
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

use zbus::{
    blocking::{
        Connection, Proxy,
        connection::Builder,
        fdo::{DBusProxy, ObjectManagerProxy},
    },
    names::BusName,
    zvariant::{ObjectPath, OwnedObjectPath},
};

use super::{AccessPoint, ConnectError, agent::PasswordAgent};

const DESTINATION: &str = "net.connman.iwd";
const STATION: &str = "net.connman.iwd.Station";
const NETWORK: &str = "net.connman.iwd.Network";
const AGENT_MANAGER_PATH: &str = "/net/connman/iwd";
const AGENT: &str = "/org/nobscur/Installer/WifiAgent";

pub(crate) fn connected_name() -> Option<String> {
    let bus = Builder::system()
        .ok()?
        .method_timeout(Duration::from_millis(500))
        .build()
        .ok()?;
    let manager = ObjectManagerProxy::builder(&bus)
        .destination(DESTINATION)
        .ok()?
        .path("/")
        .ok()?
        .build()
        .ok()?;
    manager
        .get_managed_objects()
        .ok()?
        .values()
        .find_map(|interfaces| {
            let network = interfaces.get(NETWORK)?;
            if bool::try_from(network.get("Connected")?).ok()? {
                <&str>::try_from(network.get("Name")?)
                    .ok()
                    .map(str::to_owned)
            } else {
                None
            }
        })
}

pub(crate) fn scan() -> Result<Vec<AccessPoint>, String> {
    scan_station().map_err(|error| error.to_string())
}

fn scan_station() -> zbus::Result<Vec<AccessPoint>> {
    let bus = Builder::system()?
        .method_timeout(Duration::from_secs(15))
        .build()?;
    let manager = ObjectManagerProxy::builder(&bus)
        .destination(DESTINATION)?
        .path("/")?
        .build()?;
    let objects = manager.get_managed_objects()?;
    let path = objects
        .iter()
        .find(|(_, interfaces)| interfaces.contains_key(STATION))
        .map(|(path, _)| path)
        .ok_or_else(|| zbus::Error::Failure("Wi-Fi adapter unavailable".into()))?;
    let device = Proxy::new(&bus, DESTINATION, path.as_str(), "net.connman.iwd.Device")?;
    if !device.get_property::<bool>("Powered")? {
        device.set_property("Powered", true)?;
    }
    let station = Proxy::new(&bus, DESTINATION, path.as_str(), STATION)?;
    if !station.get_property::<bool>("Scanning")? {
        station.call::<_, _, ()>("Scan", &())?;
    }
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        thread::sleep(Duration::from_millis(350));
        if !station.get_property::<bool>("Scanning")? {
            break;
        }
        if Instant::now() >= deadline {
            return Err(zbus::Error::Failure("Scan timed out".into()));
        }
    }
    let networks: Vec<(OwnedObjectPath, i16)> = station.call("GetOrderedNetworks", &())?;
    networks
        .into_iter()
        .map(|(path, signal_mbm)| {
            let network = Proxy::new(&bus, DESTINATION, path.as_str(), NETWORK)?;
            Ok(AccessPoint {
                id: path.to_string(),
                name: network.get_property("Name")?,
                security: network.get_property("Type")?,
                connected: network.get_property("Connected")?,
                known: network
                    .get_property::<OwnedObjectPath>("KnownNetwork")
                    .is_ok(),
                signal_mbm,
            })
        })
        .collect()
}

pub(crate) fn connect(
    network: &AccessPoint,
    passphrase: Option<Zeroizing<String>>,
) -> Result<(), ConnectError> {
    let using_saved_password = network.security == "psk" && passphrase.is_none();
    connect_network(network, passphrase).map_err(|error| {
        if using_saved_password
            && matches!(&error, zbus::Error::MethodError(name, ..) if name.as_str() == "net.connman.iwd.NoAgent")
        {
            ConnectError::PasswordRequired
        } else {
            ConnectError::Failed(error.to_string())
        }
    })
}

fn connect_network(
    network: &AccessPoint,
    passphrase: Option<Zeroizing<String>>,
) -> zbus::Result<()> {
    let bus: Connection = Builder::system()?
        .method_timeout(Duration::from_secs(110))
        .build()?;
    let agent = ObjectPath::try_from(AGENT)?;
    if let Some(passphrase) = passphrase {
        let owner = DBusProxy::new(&bus)?.get_name_owner(BusName::try_from(DESTINATION)?)?;
        bus.object_server().at(
            AGENT,
            PasswordAgent {
                owner,
                network: network.id.clone(),
                passphrase,
            },
        )?;
        let manager = Proxy::new(
            &bus,
            DESTINATION,
            AGENT_MANAGER_PATH,
            "net.connman.iwd.AgentManager",
        )?;
        manager.call::<_, _, ()>("RegisterAgent", &agent)?;
    }
    let proxy = Proxy::new(&bus, DESTINATION, network.id.as_str(), NETWORK)?;
    proxy.call("Connect", &())
}
