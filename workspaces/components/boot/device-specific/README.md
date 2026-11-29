# TB371FC boot configuration

[Русская версия](README.ru.md)

For the TB371FC initramfs, install `initramfs/init` as `/init` and install
`boot.toml`, `root-btrfs.toml`, and `root-f2fs.toml` from `initramfs/` under
`/etc/initium/`. Include ARM64 executables at `/bin/initium` and
`/bin/busybox`, the modules listed in `boot.toml`, and their firmware.
Set `rdinit=/init` in the kernel command line. Use `rootfstype=f2fs` for
the Arch F2FS image, which defaults to the `tb371fc-root` label. The Btrfs
profile uses the `@` subvolume and defaults to `spinel-root`. Override
either label with `root=LABEL=`. After Initium mounts the root, the script
hands PID 1 over to systemd.

To enable the splash, include `initium-gui-preview` at
`/bin/initium-gui-preview`, its ARM64 dynamic loader and libraries under
`/lib/initium/`, and the preview configuration, theme, and frame streams
described below. The init script detects the built-in DSI connector and
starts the splash before releasing DRM to the display manager. The splash
log is available at `/run/nobscur-boot/splash.log`.

Install [shutdown.toml](configs/etc/initium/shutdown.toml) to
`/etc/initium/shutdown.toml` in the installed system. It selects the
internal DSI connector, the console framebuffer, and the KTZ8866
backlight. Install and enable the units from [Initium](../Initium/README.md#shutdown-splash).

Install [theme.toml](configs/etc/initium/theme.toml) to
`/etc/initium/theme.toml` in both the initramfs and the installed system.
The boot UI and shutdown splash read the same theme.

Install [initium-preview.toml](configs/etc/initium-preview.toml) to
`/etc/initium-preview.toml` in the initramfs. The profile reads the
reserved ABL framebuffer, uses the internal DRM display and touch device,
and loads the intro and loop frame streams from the initramfs. Resolve the
DSI connector ID from sysfs for each boot when generating the runtime
config. Install the [Tux icon](configs/etc/initium-icons/tux.png) to
`/etc/initium-icons/tux.png` alongside the Android, poweroff and reboot
icons used by the image.

Tux was created by Larry Ewing with The GIMP.
[Original image and permission](https://commons.wikimedia.org/wiki/File:Tux.png).

The local `assets/boot-animation/` directory holds
`nobscur-satellite-60.frames` and `nobscur-satellite-60.loop.frames`.
Copy these files to the root of the initramfs with their original names.

Install the local BGRA captions in `assets/shutdown/` to
`/usr/share/initium/shutdown/` in the installed system. The TB371FC
profile supplies their dimensions and the outro parameters.

## RAM installer

Set `rootfstype=f2fs nobscur.installer=ram` in the kernel command line of
the installer boot image. With the existing TB371FC packaging, set it in
the DTB's `/chosen/bootargs`. Use `root=LABEL=...` to select the source
volume, which defaults to `tb371fc-root`.

Initium mounts the source read-only, copies the root into tmpfs with a
60% RAM limit, verifies the module index for the running kernel, and
unmounts the source before launching systemd. The installer services,
tools, and kernel modules then run from this copy. The original device
path is available at `/run/nobscur-boot/installer-source`.

If `userdata` contains the installer source, formatting it removes the
on-disk installer. To boot the installer again, restore the image or
provide it on another device.
