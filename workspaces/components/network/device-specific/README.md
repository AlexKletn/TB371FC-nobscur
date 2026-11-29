# TB371FC networking

[Русская версия](README.ru.md)

Include [tb371fc-network.dtsi](device-tree/tb371fc-network.dtsi) in the TB371FC board DTS. The fragment describes the shared QCA6390 power supplies and enable GPIOs, Wi-Fi on PCIe0, and Bluetooth on UART6.

The target system uses Linux `ath11k_pci` for Wi-Fi and `hci_uart` with `btqca` for Bluetooth. The firmware adapter supplies the Qualcomm firmware collected at runtime.

The Wi-Fi and Bluetooth addresses are specific to each tablet and are stored
in its `persist` partition.

## Address provisioning

The boot firmware adapter reads `wifi.address` from host-harvester and
returns the six address bytes to ath11k. The driver sets its permanent MAC
before registering the interface, so both iwd and NetworkManager receive
the factory address from Linux. An address supplied through device
properties or NVMEM takes precedence. If neither source provides a valid
address, ath11k uses the address reported by the radio firmware.

Enable `tb371fc-bluetooth-address.service` to apply the Bluetooth address
through the kernel management socket before BlueZ starts. The service skips
the write if the controller already uses the stored value.

The TB371FC profile reads addresses from `persist`, QCA6390 firmware from
`modem_b` and `bluetooth_b`, and the Goodix QSEE files from `modem_b`.
NT36532 and GPU firmware come from `vendor_a`. Host-harvester reads the
current Android metadata in `super` with `lpdump` and creates a temporary
read-only device with `dmsetup`. Arch provides these tools in
`android-tools` and `device-mapper`. The firmware adapter supplies the stock
`bdwlan.elf` to ath11k as its single-board `board.bin` fallback.
