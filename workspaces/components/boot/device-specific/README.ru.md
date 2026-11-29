# Настройки загрузки TB371FC

[English version](README.md)

В initramfs для TB371FC поместите `initramfs/init` в `/init`, а
`boot.toml`, `root-btrfs.toml` и `root-f2fs.toml` из `initramfs/` в
`/etc/initium/`. Добавьте ARM64-бинарники `/bin/initium` и `/bin/busybox`,
модули из `boot.toml` и их прошивки. В параметрах ядра задайте `rdinit=/init`.
Для образа Arch на F2FS задайте `rootfstype=f2fs`. Метка по умолчанию —
`tb371fc-root`. Профиль Btrfs монтирует подтом `@` и по умолчанию ищет
`spinel-root`. Метку можно задать через `root=LABEL=`. После монтирования
корня Initium скрипт передаёт PID 1 systemd.

Для заставки добавьте `initium-gui-preview` в `/bin/initium-gui-preview`,
его ARM64-загрузчик и библиотеки в `/lib/initium/`, а также конфиг, тему
и потоки кадров, описанные ниже. Скрипт определяет встроенный коннектор
DSI, запускает заставку и передаёт DRM менеджеру входа. Журнал заставки
доступен по пути `/run/nobscur-boot/splash.log`.

Установите [shutdown.toml](configs/etc/initium/shutdown.toml) в
`/etc/initium/shutdown.toml` основной системы. Конфиг задаёт встроенный DSI,
кадровый буфер консоли и подсветку KTZ8866. Установите и включите юниты
из [Initium](../Initium/README.ru.md#заставка-выключения).

Установите [theme.toml](configs/etc/initium/theme.toml) в
`/etc/initium/theme.toml` в initramfs и в основной системе. Файл задаёт
общую тему экрана загрузки и заставки выключения.

Установите [initium-preview.toml](configs/etc/initium-preview.toml) в
`/etc/initium-preview.toml` в initramfs. В профиле заданы зарезервированный
буфер ABL, встроенный экран DRM, тачскрин и потоки кадров из initramfs.
При формировании конфига для запуска определяйте ID коннектора DSI
через sysfs. Установите [иконку Tux](configs/etc/initium-icons/tux.png)
в `/etc/initium-icons/tux.png` рядом с иконками Android, выключения
и перезагрузки из образа.

Tux нарисовал Ларри Юинг в GIMP.
[Источник и условия использования](https://commons.wikimedia.org/wiki/File:Tux.png).

Локальная директория `assets/boot-animation/` содержит
`nobscur-satellite-60.frames` и `nobscur-satellite-60.loop.frames`.
При сборке поместите оба файла в корень initramfs с исходными именами.

Установите локальные подписи BGRA из `assets/shutdown/` в
`/usr/share/initium/shutdown/` в основной системе. Профиль TB371FC
задаёт размеры подписей и параметры финальной анимации.

## Установочная среда в RAM

Для загрузки установочного профиля в RAM добавьте
`rootfstype=f2fs nobscur.installer=ram` к командной строке ядра.
`root=LABEL=...` выбирает исходный том. Для готового образа по умолчанию
используется `tb371fc-root`. Initium монтирует том только для чтения,
копирует файлы, права, ACL и расширенные атрибуты в tmpfs с лимитом 60%
RAM, проверяет индекс модулей текущего ядра и отмонтирует исходный том
до запуска systemd. Сервисы, бинарники и модули установочной среды
после этого читаются из tmpfs. Путь исходного устройства записывается в
`/run/nobscur-boot/installer-source`.

Если исходный образ лежит на `userdata`, после его форматирования
для повторной загрузки установщика понадобится заново записать образ
или предоставить его на другом носителе.

Для Adreno 650 в initramfs можно включить только upstream SQE `0x112`
из `linux-firmware` по пути `/etc/initium/linux-firmware/qcom/a650_sqe.fw`.
SHA‑256 — `c863ceac3a823af215205d7803776bfdc68098c2c2a5d2fd05b4aa77cd336b4b`.
Рядом положите `LICENSE.qcom` и `NOTICE.qcom` из каталога `LICENSES`
upstream. Initium копирует SQE в `/run` и подключает временный профиль
host-harvester. SQE и остальные прошивки Adreno выдаются ядру через
один и тот же механизм. Исходный профиль на диске остаётся прежним.
