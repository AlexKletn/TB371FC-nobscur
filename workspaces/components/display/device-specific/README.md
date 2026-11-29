# TB371FC display

[Русская версия](README.ru.md)

Include the [Device Tree fragment](device-tree/tb371fc-display.dtsi) in the board DTS with the SM8250 nodes and board regulators. It describes the internal panel, both DSI links, and both backlight controllers for direct boot through ABL. It includes the [SPI touchscreen fragment](device-tree/tb371fc-touch.dtsi). The touchscreen follows the panel, and Linux input derives pen axis resolution from the panel dimensions in millimeters.

The [Tianma TOML profile](profiles/tianma.toml) holds the reset sequence, DSI commands, and frame timings for 30, 60, 120, and 144 Hz. Set `PANEL_PROFILE` to its absolute path when building NT36532-driver. The Linux integration supplies the DSC picture parameter set for each DSI channel.

Install the [modprobe config](configs/etc/modprobe.d/nt36532.conf) at `/etc/modprobe.d/nt36532.conf` and include it in the direct-boot initramfs. Load `nt36532` explicitly from the initramfs. The config disables alias-based autoloading and selects the external Tianma `_6` firmware by default. Pass a different `fw_name` to select the packed 12-bit image.

The [udev rule](configs/etc/udev/rules.d/99-spinel-backlight.rules) belongs at `/etc/udev/rules.d/99-spinel-backlight.rules`. The screen service needs write access to the backlight brightness through the `video` group.

## TB371FC touch profiles

| Profile | External firmware |
| --- | --- |
| [Tianma packed 12-bit](profiles/touch/tianma-packed12.toml) | `novatek/novatek_ts_tm_fw.bin` |
| [Tianma big-endian 16-bit](profiles/touch/tianma-big-endian16.toml) | `novatek/novatek_ts_tm_fw_6.bin` |

Set `TOUCH_PROFILES_DIR` to the absolute path of [profiles/touch](profiles/touch/) when building `panel-touch`.
### Runtime firmware delivery

Install the ARM64 binary from [firmware-adapter](../firmware-adapter/) at
`/usr/local/libexec/firmware-adapter` and start `host-harvester.service`.
The harvester profile must define `touch.firmware` using the matching file on
the tablet's source partition. Configure that source before deploying.

The board kernel enables the Linux firmware sysfs fallback. The adapter runs
from initramfs and then from [host-firmware-adapter.service](../../boot/device-specific/configs/etc/systemd/system/host-firmware-adapter.service).
When NT36532 requests firmware, the adapter receives a read-only FD from host-harvester and streams
its contents to the pending kernel request. Keep the firmware payload out of
both initramfs and the Arch image. For another firmware variant, update the
[request map](../../boot/device-specific/configs/etc/host-harvester-firmware.map)
and select the corresponding source in the profile.

### Adreno 650

The stock SQE on the test TB371FC is version `0x93`. MSM requires version
`0x95` or newer. The verified linux-firmware SQE `0x112` has SHA-256
`c863ceac3a823af215205d7803776bfdc68098c2c2a5d2fd05b4aa77cd336b4b`.
[File in linux-firmware](https://gitlab.com/kernel-firmware/linux-firmware/-/blob/main/qcom/a650_sqe.fw)

For a device with older SQE, provision this file on the tablet at
`/var/lib/host-harvester-inputs/a650-sqe-0112/a650_sqe.fw` and move the
`gpu.sqe` entry from `vendor_a` to this profile source. GMU and the
signed ZAP continue to come from `vendor_a`.

```toml
[[sources]]
path = "/var/lib/host-harvester-inputs/a650-sqe-0112"

[[sources.entries]]
key = "gpu.sqe"
path = "a650_sqe.fw"
kind = "file"
```

If the store already exists, collect with the updated profile into a new
store. After collection, stop the serving services, back up the old store,
put the new store in its place, and reboot.
