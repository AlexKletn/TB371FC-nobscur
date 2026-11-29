pub(crate) enum UsbPower {
    Unknown,
    Disconnected,
    Connected {
        mode: Option<String>,
        voltage_volts: Option<f64>,
    },
}
