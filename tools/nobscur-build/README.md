# nobscur-build

[Русская версия](README.ru.md)

Rust CLI for building TB371FC system artifacts. The stages documented here
build the kernel, initramfs, and Android boot image for the `boot_a`
partition. Run these commands from the repository root.

```sh
cargo build --locked --target-dir roms/build/tools --manifest-path tools/nobscur-build/Cargo.toml
builder=roms/build/tools/debug/nobscur-build
"$builder" --help
"$builder" check-patches
```

`check-patches` applies the series in order to a temporary checkout of the
kernel revision. It reports the first failing patch and leaves the kernel
submodule untouched.

`roms/` holds TB371FC build artifacts. `roms/build/` holds intermediate
files and local build tools. `roms/images/` holds images ready for
deployment. `roms/archive/` holds previous experiments and their logs.
The tool creates its output directories automatically. Use `--workspace`
when running from another directory. `--output` changes the name inside
the stage's output directory.

## Boot image build stages

1. Run `"$builder" kernel --board "$board_dts" --base-config "$base_config"
   --jobs 8` on a host with the ARM64 Linux kernel build dependencies and the
   LLVM/Rust toolchain. The default output directory is `roms/build/kernel/` and
   must be new. The tool merges the base config, `workspaces/kernel/tb371fc.config`,
   then component `device-specific/kernel.config` fragments by component
   name. The board DTS may include `nobscur/<component>/<fragment>.dtsi`.
   Kbuild produces `build/arch/arm64/boot/Image.gz`, the board DTB at
   `build/arch/arm64/boot/dts/qcom/nobscur-tb371fc.dtb`, and in-tree modules.
2. Build the external modules against that Kbuild output. Prepare a
   `gen_init_cpio` manifest listing `/init`, Initium, its runtime libraries,
   modules, firmware, and boot resources. Use
   `"$builder" ramdisk --generator "$gen_init_cpio" --manifest "$manifest"`
   to build `roms/build/initramfs.cpio.gz`. The manifest resolves
   input paths relative to its own directory. An existing compressed
   initramfs can be supplied directly to the next stage.
3. Run `"$builder" pack --kernel "$image_gz" --dtb "$dtb"
   --initramfs "$initramfs" --partition-size "$boot_a_bytes"`. The default
   output is `roms/images/boot.img`.
   This stage requires `mkbootimg` and `unpack_bootimg`. It checks the size
   limit, unpacks the result and compares all three payloads before publishing.
   Read `boot_a_bytes` from the target, for example with
   `blockdev --getsize64 /dev/disk/by-partlabel/boot_a`.

The board DTS, base config, and initramfs manifest are explicit inputs.
Board firmware and private assets can stay outside the repository. The
tool builds files locally. Flashing and rootfs assembly are separate steps.

## Arch Linux ARM profiles

For early host-data collection, include `display.toml`, `harvest.toml`,
and `host-harvester-early` from
`workspaces/components/boot/device-specific/initramfs/` under
`/etc/initium/` in the initramfs manifest. Include the matching `dm-mod.ko`
under `/modules/` when device-mapper is a module.

Install the ARM64 `host-harvester` and `firmware-adapter` binaries in the
prepared Arch system at `/usr/local/bin/host-harvester` and
`/usr/local/libexec/firmware-adapter`. After mounting the prepared root,
Initium collects into `/var/lib/host-harvester`, starts the socket, and
loads the display driver. The regular `host-harvester.service` serves the
same store after switch-root.

```sh
"$builder" userspace --profile system
"$builder" userspace --profile installer
```

Each command publishes `packages.txt` and `overlay/` under
`roms/build/archlinux-<profile>/`. Use the package list to prepare an ARM64
rootfs, then install the contents of `overlay/` into it. The system profile
includes the F2FS `fstab`. The installer profile selects the installer
packages and the board display configuration.

Profiles in `workspaces/userspace/archlinux/profiles/` select `package_lists`
and files under `overlay/` by relative path. Each `[[fragments]]` entry selects
a `component` and a `path` under its `device-specific/configs/`. The `path`
also determines the file's destination in the rootfs. A fragment can declare
required `packages` from the selected lists and absolute `executables` that
must exist in a prepared `--rootfs`. Use `replace = true` to explicitly
replace a previously selected file at the same path. Relative symlinks need
their targets in the overlay.

### F2FS root image

```sh
"$builder" rootfs --source "$arch_rootfs_tar" --modules "$modules_tar" \
  --kernel-release "$kernel_release"
```

Prepare the source archive from an Arch Linux ARM aarch64 root with the
system profile's packages already installed. The modules archive must
contain `usr/lib/modules/<kernel-release>/` with the modules from the
matching kernel build and its `depmod` index. Both archives accept plain
tar, gzip, xz, or zstd. The command uses the prepared system profile by
default. Pass `--userspace` to select another prepared system profile.

`rootfs` uses `bsdtar`, `mkfs.f2fs`, `guestfish`, and `fsck.f2fs`. It applies the
overlay inside a virtual appliance with ACLs and extended attributes
enabled. The default image capacity is estimated from the unpacked archive
sizes plus F2FS reserve. `--size-mib` overrides it. The verified image is
published to `roms/images/archlinux-tb371fc.img`. The installer expands
the filesystem after writing it to the selected partition.
