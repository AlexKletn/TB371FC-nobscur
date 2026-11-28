# Кнопки TB371FC

[English version](README.md)

Подключайте [фрагмент Device Tree](device-tree/tb371fc-buttons.dtsi) в DTS платы после включений SoC и PMIC. Фрагмент описывает кнопки питания и громкости.

Установите [профиль evntwire](configs/etc/evntwire/evntwire.toml) по пути `/etc/evntwire/evntwire.toml`. Он сопоставляет три устройства ввода с логическими кнопками. Адаптер физических устройств ввода в evntwire ещё предстоит подключить.
