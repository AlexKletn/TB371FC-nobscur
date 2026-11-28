# TFA9894 driver

[Русская версия](README.ru.md)

Linux ASoC driver for the Goodix/NXP TFA9894 audio amplifier. The `no_std`
crate implements N1A1 register initialization, DSP container and mailbox
handling, playback, and speaker controls. The Linux adapter supplies I²C,
firmware loading, reset GPIO, and ALSA integration.

Build the module against the configured target kernel tree with Rust and ASoC
enabled. For an AArch64 cross-build, run from the repository root:

```sh
make -C "$KERNEL_BUILD" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- \
    M="$PWD/kernel" modules
```

The Device Tree node uses `compatible = "goodix,tfa9894"`, an I²C address,
and an optional `reset-gpios` property. Set `firmware-name` to a board-specific
DSP container relative to the kernel firmware directory. The `firmware_name`
module parameter supplies a fallback. Set `goodix,profile-name` to the
container profile, with `music` as the default. Supply the container separately.

The DAI is `tfa9894-hifi`. The codec exposes `Speaker Volume`,
`Speaker Switch`, and `Speaker Slot` ALSA controls.
