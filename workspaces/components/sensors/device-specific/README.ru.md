# Датчики TB371FC

[English version](README.md)

Установите [50-feeling-relay.toml](configs/etc/evntwire/evntwire.d/50-feeling-relay.toml)
в `/etc/evntwire/evntwire.d/50-feeling-relay.toml`. Он добавляет входы
Evntwire рядом с физическими кнопками из основного конфига.

Для устройств ввода Linux задайте имена `feeling-relay lid` и
`feeling-relay gestures`. Чехол обновляет состояние `lid.closed`
через `SW_LID`. Задайте пользовательские коды `MSC_GESTURE` для жестов:
`1` — пробуждение, `2` — наклон. Evntwire получает их от источника
`slpi` как события `gesture`.

Установите [feeling-relay.toml](configs/etc/feeling-relay/feeling-relay.toml)
в `/etc/feeling-relay/feeling-relay.toml` и передайте этот путь демону.
В профиле указаны каналы SLPI планшета, а имена устройств и коды жестов
совпадают с фрагментом Evntwire.

Профиль включает все 16 каналов измерений и событий из реестра планшета.
`gyro_cal`, `mag_cal` и `resampler` — служебные каналы калибровки и
ресемплинга. Для Evntwire используются коды движения 3 (значительное
движение), 4 (движение) и 5 (покой). Ключи публикации IIO включаются
после загрузки модуля `feelrel_iio` под ядром планшета.

Установите [правило матрицы акселерометра](configs/etc/udev/rules.d/98-feeling-relay-mount-matrix.rules)
в `/etc/udev/rules.d/98-feeling-relay-mount-matrix.rules`. Оно задаёт
ориентацию осей относительно панели для потребителей IIO. Форматы
отчётов прошивки TB371FC находятся в секции `[slpi.reports]` профиля.
