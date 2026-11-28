# TB371FC USB

[Русская версия](README.ru.md)

Include the [USB Device Tree fragment](device-tree/tb371fc-usb.dtsi) in the TB371FC board DTS. It describes the USB-C connector, DWC3 host and peripheral roles, USB 2.0 PHY tuning, USB 3 and DisplayPort routing through the QMP PHY, the PS5169 redriver, the FSA4480 switch, and host VBUS from the PM8150B.

Include the [power-manager fragment](../../power-manager/device-specific/device-tree/tb371fc-power.dtsi) in the same board DTS. It provides the connector's sink PDO and PPS limits. The USB fragment declares the source PDO for host mode.

Build `ps5169.ko` from the [PS5169-driver submodule](../drivers/PS5169-driver/) for the target kernel and include it in the direct-boot initramfs. Set `PS5169_PROFILE` to the absolute path of the [TB371FC register profile](profiles/tb371fc.toml) when building the module. The Device Tree fragment enables deferred probe on chip ID timeout. The [kernel patch series](../../../kernel/patches/series) supplies the Rust I²C and DisplayPort integration. The fragment was checked by compiling it together with the power-manager profile. USB host mode, SuperSpeed, and DisplayPort remain to be tested with this assembly on TB371FC.
