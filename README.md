# TB371FC Nobscur

Linux bring-up for the Lenovo TB371FC tablet. The workspace contains the board
device tree, kernel patches, boot configuration, and Arch Linux ARM profiles.

Initialize the submodules from the repository root, then apply Android logical
partition support to the pinned host-harvester checkout.

```sh
git submodule update --init --recursive
git -C workspaces/components/host-harvester apply \
  "$PWD/workspaces/patches/host-harvester-android-lp.patch"
```

Build and packaging instructions are in the [nobscur-build guide](tools/nobscur-build/README.md)
and [its Russian version](tools/nobscur-build/README.ru.md).
Board data and firmware are collected on the tablet during early boot.
