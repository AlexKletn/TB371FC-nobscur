# USB на TB371FC

[English version](README.md)

Подключите [фрагмент Device Tree USB](device-tree/tb371fc-usb.dtsi) в DTS планшета. Он описывает разъём USB-C, роли хоста и периферии DWC3, настройки PHY USB 2.0, разводку USB 3 и DisplayPort через QMP PHY, редрайвер PS5169, коммутатор FSA4480 и питание VBUS от PM8150B при работе хостом.

В тот же DTS подключите [фрагмент power-manager](../../power-manager/device-specific/device-tree/tb371fc-power.dtsi). Он задаёт профиль потребителя питания и лимиты PPS. Профиль отдачи питания в режиме хоста находится во фрагменте USB.

Соберите `ps5169.ko` из [субмодуля PS5169-driver](../drivers/PS5169-driver/) для целевого ядра и добавьте модуль в initramfs прямой загрузки. При сборке модуля укажите абсолютный путь к [профилю регистров TB371FC](profiles/tb371fc.toml) через `PS5169_PROFILE`. Фрагмент Device Tree включает отложенную привязку при тайм-ауте чтения ID. [Серия патчей ядра](../../../kernel/patches/series) предоставляет интерфейс Rust I²C и интеграцию DisplayPort. Фрагмент проверен совместной сборкой с профилем power-manager. Режим хоста, SuperSpeed и DisplayPort в этой сборке ещё предстоит проверить на TB371FC.
