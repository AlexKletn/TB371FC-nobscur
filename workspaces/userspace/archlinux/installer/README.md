# Nobscur installer

The installer opens in Cage and reads the battery and Wi-Fi link state
from sysfs. Run it as an unprivileged Wayland client. Each screen has its
own `.okui` file under `src/ui/components/`.
Cage starts with GLES2 and retries with Pixman if the accelerated session
fails. The installer session applies a scale of 1.75 to DSI-1.

Run `nobscur-installer --demo` to open a decorated desktop window with
sample battery readings and a simulated Wi-Fi scan and connection.

The Wi-Fi indicator opens the network list. Select a network to connect
through iwd. For personal Wi-Fi, enter the passphrase in the password dialog
using the installer’s on-screen keyboard. The installer supports open and personal networks.
The installer profile enables iwd's IP configuration with systemd-resolved.

The installer starts OpenSSH on port 22. On first boot it generates an
eight-character root password and displays it with `root@<IPv4>` once an
address is available. The initial password is specific to the tablet and
is stored in a root-only state directory. The graphical installer receives
it as a systemd credential. Standard authorized keys also work. OpenSSH
generates its host keys on the tablet when they are missing.

Build the ARM64 binary in the repository root with the Rust AArch64 GNU
target and `aarch64-linux-gnu-gcc` installed. Set `arch_sysroot` to the
prepared Arch Linux ARM rootfs so the binary links against the target's glibc:

```sh
CARGO_TARGET_DIR="$PWD/roms/build/installer-arm64" \
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
cargo rustc --locked --release --target aarch64-unknown-linux-gnu \
  --manifest-path workspaces/userspace/archlinux/installer/Cargo.toml -- \
  "-Clink-arg=--sysroot=$arch_sysroot" "-Clink-arg=-L$arch_sysroot/usr/lib"
```

Assemble the `installer` userspace profile with `nobscur-build` and install
the resulting binary into its overlay before creating the rootfs:

```sh
nobscur-build userspace --profile installer --output archlinux-installer-ui
install -Dm755 \
  roms/build/installer-arm64/aarch64-unknown-linux-gnu/release/nobscur-installer \
  roms/build/archlinux-installer-ui/overlay/usr/local/bin/nobscur-installer
```

Pass the prepared profile to `nobscur-build rootfs --userspace`. The first
screen opens in Cage when Arch reaches `graphical.target`.

The test tablet uses an SQE supplied at runtime. See the [Adreno setup](../../../components/display/device-specific/README.md) before running the installer on a fresh tablet.

## Install Arch from the RAM environment

The installer profile embeds the system profile's package list and
configuration. The wizard submits its choices after confirmation.
The separate progress screen replaces the wizard process and shows
the six actual executor stages and the latest log line. Its counter
tracks completed stages. For a console run as root:

```sh
/usr/local/libexec/nobscur-install-arch --network \
  alex tb371fc Europe/Moscow ru_RU.UTF-8 en_US.UTF-8 -- \
  --dm=gdm gnome-shell gnome-session gnome-control-center nautilus
```

The executor downloads the same Arch Linux ARM `core.db` from each
candidate in the distribution mirror list and the Nobscur mirror list,
with a five-second limit
per request. It verifies that the response is an archive, sorts usable
mirrors by measured bytes per second, and uses that order in pacman.
It prefers HTTPS where a listed mirror supports it. Package signatures
are required. Package resolution happens before changes to `userdata`.
The package cache is kept at `/userspace/.nobscur-package-cache` on
`userdata`, so a retry can reuse already downloaded packages.

Extra package names go after `--`. The executor can enable GDM or SDDM.
It copies the installer's saved Wi-Fi profiles and enables iwd on the
installed system.

### Bundled Nobscur packages

Use `tools/nobscur-build/package-local-arm64 OUTPUT_NAME KEYBOARD EVNTWIRE
FEELING_RELAY AUDIO_SERVICE` with the matching AArch64 executables. Build
the installer profile with
`--local-packages roms/build/OUTPUT_NAME` to embed the archives in the
image. The keyboard executable comes from the obscur.kit version of
obscur.virtual-keyboard. The network executor installs the keyboard
from the image when selected and enables evntwire and feeling-relay
alongside the installed audio topology and UCM data.

### Offline archive

For offline installation, build the system profile with `sudo` and the
modules for the running Nobscur kernel. Export the verified system image
to an archive with numeric ownership, ACLs and extended attributes:

```sh
guestfish --ro --format=raw -a roms/images/archlinux-tb371fc-system.img \
  run : mount-ro /dev/sda / : tar-out / roms/images/archlinux-system.tar \
  numericowner:true xattrs:true acls:true
```

Use a system image rebuilt with the current profile. Keep the trusted
archive on a separate volume or network mount. In the RAM installer,
run the executor as root:

```sh
/usr/local/libexec/nobscur-install-arch --install \
  /mnt/source/archlinux-system.tar alex tb371fc Europe/Moscow \
  ru_RU.UTF-8 en_US.UTF-8
```

The executor reads the account password from the terminal or one line
of standard input. It requires an unmounted F2FS on `userdata`, expands
it offline when needed, and stages the new system under `/userspace`.
It publishes `/userspace/archlinux` after configuring the account,
hostname and locales. An existing Arch directory prevents replacement.

Use `rootfstype=f2fs nobscur.root=archlinux` in the boot image's DTB command
line to boot the resulting root. With `nobscur.installer=auto`, Initium
starts the RAM installer until a completed installation is present and
then boots the installed Arch. The forced RAM boot remains available for
recovery.
