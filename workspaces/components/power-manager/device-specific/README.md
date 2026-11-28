# TB371FC power management

[Русская версия](README.ru.md)

TB371FC uses stock UPower with the physical MM8013 battery and the USB-C power source exposed by TCPM.

## TB371FC charger module

Include `device-tree/tb371fc-power.dtsi` in the TB371FC base tree in place of the legacy `lenovo,spinel-smb5` charger declaration. The power fragment supplies the battery and fuel gauge nodes and configures the Type-C sink. Build the kernel with the power-supply and TCPM patches in the kernel patch series, and build `pm8150b_smb5.ko` against the same kernel. Install the module with its matching kernel and DTB. Load it from the initramfs or through the OF module alias after boot.

The initial profile negotiates fixed 5 V and can request PPS within 5–9 V. The PD input ceiling is 2.75 A. The default charge window is 75–80%, the software battery-temperature window is 10–44.9 °C, and battery current and voltage ceilings come from the base tree. The real MM8013 battery remains visible to UPower and exports the standard charge threshold and behaviour controls.

The profile starts the PPS request 250 ms after a fixed contract. The TCPM connector properties `pps-max-microamp` and `pps-operating-microwatt` set the 2.8 A request ceiling and the 5 W operating-power threshold. `pps-requires-power-path` requires the charger notifier for PPS. The profile requests 9 V 250 ms after PPS is confirmed if the source supports that voltage. With the 2.75 A input limit, the nominal input ceiling at 9 V is 24.75 W.

The PM8150L charger-skin thermistor caps battery charge current from 36 °C, with separate limits for PPS and other sources. The driver samples the thermistor once per second while USB power is available and suspends battery charging if the sensor cannot be read.

For bring-up, verify the driver link under the PMIC charger node, read the battery charge threshold and behaviour attributes, and check TCPM online state and negotiated limits with an ordinary USB source and a PPS source. Confirm detach recovery and charge inhibition before relying on this profile in daily use.

MM8013 reports `Not charging` when external power is online, SMB5 confirms that charging is disabled, and measured battery current is zero. Measured discharge still takes precedence. The gauge emits a battery change event so UPower can update its state.

## Technical debt

- Investigate why the battery continues to discharge after USB-C power becomes available and before the transition to PPS. In one test, UPower reported external power after about 0.15 seconds and battery charging after about 18 seconds, measured from the first TCPM event. Preserve the measured current direction when reporting battery state.

## Hide the battery for diagnostics

The [temporary systemd drop-in](configs/run/systemd/system/upower.service.d/90-nobscur-hide-mm8013.conf) hides MM8013 from UPower while keeping it accessible in sysfs.

On the tablet, check that `readlink -f /sys/class/power_supply/mm8013` matches the path in `InaccessiblePaths`. Run the following commands from this directory on the tablet.

```sh
sudo install -D -m 0644 \
  configs/run/systemd/system/upower.service.d/90-nobscur-hide-mm8013.conf \
  /run/systemd/system/upower.service.d/90-nobscur-hide-mm8013.conf
sudo systemctl daemon-reload
sudo systemctl restart upower.service
upower -e
cat /sys/class/power_supply/mm8013/capacity
```

The UPower list should omit `battery_mm8013`, and sysfs should still report the charge percentage. While the battery is hidden, UPower cannot act on its critical discharge. The drop-in under `/run` expires on reboot.

## Restore battery visibility

```sh
sudo rm /run/systemd/system/upower.service.d/90-nobscur-hide-mm8013.conf
sudo systemctl daemon-reload
sudo systemctl restart upower.service
upower -e
```
