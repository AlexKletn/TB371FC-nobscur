use std::path::Path;

use crate::power_supply::PowerStatus;
use crate::ssh::SshStatus;
use crate::usb_power::UsbPower;
use crate::wifi_status::WifiStatus;

pub(crate) struct DeviceStatus {
    pub power: PowerStatus,
    pub wifi: WifiStatus,
    pub wifi_name: Option<String>,
    pub ssh: SshStatus,
}

impl DeviceStatus {
    pub fn demo() -> Self {
        Self {
            power: PowerStatus {
                capacity: Some(68),
                battery: "power-charging",
                current_amps: Some(1.42),
                usb: UsbPower::Connected {
                    mode: Some("USB PD PPS".into()),
                    voltage_volts: Some(9.0),
                },
            },
            wifi: WifiStatus::Disconnected,
            wifi_name: None,
            ssh: SshStatus::demo(),
        }
    }

    pub fn read() -> Self {
        Self {
            power: PowerStatus::read(Path::new("/sys/class/power_supply")),
            wifi: WifiStatus::read(Path::new("/sys/class/net")),
            wifi_name: None,
            ssh: SshStatus::read(),
        }
    }
}
