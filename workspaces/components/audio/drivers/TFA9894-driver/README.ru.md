# Драйвер TFA9894

[English version](README.md)

Драйвер Linux ASoC для усилителя Goodix/NXP TFA9894. Крейт `no_std`
инициализирует регистры N1A1, обрабатывает DSP-контейнер и команды DSP,
управляет воспроизведением и настройками динамика. Адаптер Linux предоставляет
I²C, загрузку прошивки, GPIO сброса и интерфейс ALSA.

Для сборки нужен подготовленный каталог сборки целевого ядра с Rust и ASoC.
Пример кросс-сборки для AArch64 из корня репозитория:

```sh
make -C "$KERNEL_BUILD" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- \
    M="$PWD/kernel" modules
```

В узле Device Tree укажите `compatible = "goodix,tfa9894"`, адрес I²C и при
необходимости `reset-gpios`. В `firmware-name` задайте путь к DSP-контейнеру
платы относительно каталога прошивок ядра. Параметр модуля `firmware_name`
задаёт запасное значение. Свойство `goodix,profile-name` выбирает профиль
контейнера, по умолчанию `music`. Контейнер поставляется отдельно.

DAI называется `tfa9894-hifi`. В ALSA доступны `Speaker Volume`,
`Speaker Switch` и `Speaker Slot`.
