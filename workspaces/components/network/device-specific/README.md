# TB371FC networking

[Русская версия](README.ru.md)

Include [tb371fc-network.dtsi](device-tree/tb371fc-network.dtsi) in the TB371FC board DTS. The fragment describes the shared QCA6390 power supplies and enable GPIOs, Wi-Fi on PCIe0, and Bluetooth on UART6.

The target system uses Linux `ath11k_pci` for Wi-Fi and `hci_uart` with `btqca` for Bluetooth. Supply the matching Qualcomm firmware on the target filesystem.

The MAC address and Bluetooth address belong to the individual tablet. The address services use the values stored in the tablet’s persist partition.

## Address provisioning

Install the ARM64 `host-harvester` binary at `/usr/local/bin/host-harvester` and place the contents of [configs](configs/) at the corresponding system paths. Enable `tb371fc-wifi-address.service` and `tb371fc-bluetooth-address.service`. They start the reader and wait for its socket before NetworkManager and BlueZ.

Wi-Fi uses the stored address as the NetworkManager default for `wlp1s0`. Per-connection settings can override it. Bluetooth configures the tablet's UART controller through the kernel management socket and waits for the controller's readiness event. If the controller already uses the stored address, it skips the write. The services read the addresses through host-harvester and leave the source partition read-only during import.

The TB371FC profile reads addresses from `persist`, QCA6390 firmware from
`modem_b` and `bluetooth_b`, and the Goodix QSEE files from `modem_b`.
NT36532 and GPU firmware come from `vendor_a`. Host-harvester reads the
current Android metadata in `super` with `lpdump` and creates a temporary
read-only device with `dmsetup`. Arch provides these tools in
`android-tools` and `device-mapper`. The `wifi.stock-bdwlan` key provides the stock
`bdwlan.elf` file. Format conversion for ath11k sits with its consumer.
