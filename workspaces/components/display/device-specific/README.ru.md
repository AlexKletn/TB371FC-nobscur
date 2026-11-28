# Дисплей TB371FC

[English version](README.md)

Подключайте [фрагмент Device Tree](device-tree/tb371fc-display.dtsi) в DTS платы вместе с узлами SM8250 и регуляторами платы. Он описывает встроенную панель, оба канала DSI и обе микросхемы подсветки для прямой загрузки через ABL. Он также подключает [фрагмент тачскрина SPI](device-tree/tb371fc-touch.dtsi). Тачскрин следует за панелью, а Linux input вычисляет разрешение осей пера по её размерам в миллиметрах.

[TOML-профиль панели Tianma](profiles/tianma.toml) содержит последовательность сброса, DSI-команды и тайминги кадра для 30, 60, 120 и 144 Гц. При сборке NT36532-driver передайте его абсолютный путь в `PANEL_PROFILE`. Параметры DSC (PPS) для каждого канала DSI передаёт Linux-драйвер.

Установите [конфиг modprobe](configs/etc/modprobe.d/nt36532.conf) в `/etc/modprobe.d/nt36532.conf` и включите его в initramfs прямой загрузки. Загружайте `nt36532` из initramfs явно. Конфиг отключает автозагрузку по псевдониму и задаёт внешний образ Tianma `_6` по умолчанию. Для 12-битного образа передайте другое значение `fw_name`.

[Правило udev](configs/etc/udev/rules.d/99-spinel-backlight.rules) устанавливается в `/etc/udev/rules.d/99-spinel-backlight.rules`. Службе экрана нужен доступ на запись к яркости подсветки через группу `video`.

## Профили тачскрина

| Профиль | Внешняя прошивка |
| --- | --- |
| [Tianma, упакованные 12 бит](profiles/touch/tianma-packed12.toml) | `novatek/novatek_ts_tm_fw.bin` |
| [Tianma, 16 бит big-endian](profiles/touch/tianma-big-endian16.toml) | `novatek/novatek_ts_tm_fw_6.bin` |

При сборке `panel-touch` передайте абсолютный путь к [profiles/touch](profiles/touch/) в `TOUCH_PROFILES_DIR`.
### Получение прошивки во время работы

Установите ARM64-бинарник [firmware-adapter](../firmware-adapter/) в
`/usr/local/libexec/firmware-adapter` и запустите `host-harvester.service`.
В профиле host-harvester укажите файл на исходном разделе планшета под
ключом `touch.firmware`.

В ядре платы включён механизм загрузки прошивок через sysfs.
[Правило udev](configs/etc/udev/rules.d/80-nt36532-firmware.rules) запускает
адаптер по запросу штатной прошивки NT36532. Адаптер получает от host-harvester
дескриптор только для чтения и передаёт байты ядру через sysfs. Прошивку
хранит host-harvester на планшете. Для другого варианта прошивки обновите имя
запроса в правиле и источник в профиле.
