use std::fs;
use std::path::Path;

use crate::usb_power::UsbPower;

pub(crate) struct PowerStatus {
    pub capacity: Option<i64>,
    pub battery: &'static str,
    pub current_amps: Option<f64>,
    pub usb: UsbPower,
}

impl PowerStatus {
    pub fn read(supplies: &Path) -> Self {
        let battery = supplies.join("mm8013");
        let capacity = number(&battery, "capacity").filter(|value| (0..=100).contains(value));
        let status = attribute(&battery, "status");
        let state = match status.as_deref() {
            Some("Charging") => "power-charging",
            Some("Discharging") => "power-discharging",
            Some("Full") => "power-full",
            Some("Not charging") => "power-paused",
            _ => "power-unknown",
        };
        Self {
            capacity,
            battery: state,
            current_amps: number(&battery, "current_now").map(|value| value as f64 / 1_000_000.0),
            usb: usb_status(supplies).unwrap_or(UsbPower::Unknown),
        }
    }
}

fn usb_status(supplies: &Path) -> Option<UsbPower> {
    let source = fs::read_dir(supplies)
        .ok()?
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("tcpm-source-psy-")
        })?
        .path();
    match number(&source, "online")? {
        0 => Some(UsbPower::Disconnected),
        1 | 2 => {
            let types = attribute(&source, "usb_type").unwrap_or_default();
            let mode = types
                .split_once('[')
                .and_then(|(_, value)| value.split_once(']'))
                .map(|(mode, _)| match mode {
                    "C" => "USB Type-C",
                    "PD_PPS" | "PD_PPS_SPR_AVS" => "USB PD PPS",
                    "PD" => "USB PD",
                    other => other,
                });
            Some(UsbPower::Connected {
                mode: mode.map(str::to_owned),
                voltage_volts: number(&source, "voltage_now")
                    .filter(|voltage| *voltage > 0)
                    .map(|voltage| voltage as f64 / 1_000_000.0),
            })
        }
        _ => None,
    }
}

fn attribute(device: &Path, name: &str) -> Option<String> {
    fs::read_to_string(device.join(name))
        .ok()
        .map(|value| value.trim().to_owned())
}

fn number(device: &Path, name: &str) -> Option<i64> {
    attribute(device, name)?.parse().ok()
}
