use std::{num::NonZeroUsize, path::PathBuf};

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(version, about = "Build artifacts for the Lenovo TB371FC")]
pub struct Cli {
    /// Repository root.
    #[arg(long, global = true, default_value = ".")]
    pub workspace: PathBuf,
    #[command(subcommand)]
    pub stage: Stage,
}

#[derive(Subcommand)]
pub enum Stage {
    /// Check the complete patch series against the checked-out kernel revision.
    CheckPatches,
    /// Build the patched ARM64 kernel, board DTB and in-tree modules.
    Kernel(KernelArgs),
    /// Assemble a gzip initramfs from a kernel gen_init_cpio manifest.
    Ramdisk(RamdiskArgs),
    /// Assemble the package list and file overlay for an Arch Linux ARM profile.
    Userspace(UserspaceArgs),
    /// Package a prepared Arch Linux ARM rootfs as a compact F2FS image.
    Rootfs(RootfsArgs),
    /// Package a kernel, board DTB and compressed initramfs for boot_a.
    Pack(PackArgs),
}

#[derive(Args)]
pub struct KernelArgs {
    /// Board DTS, with includes relative to the kernel Qualcomm DTS directory.
    #[arg(long)]
    pub board: PathBuf,
    /// A complete base kernel config to merge with the repository fragments.
    #[arg(long)]
    pub base_config: PathBuf,
    /// New directory name inside roms/build/ for patched sources and Kbuild output.
    #[arg(long, default_value = "kernel")]
    pub output: PathBuf,
    #[arg(long, default_value = "1")]
    pub jobs: NonZeroUsize,
}

#[derive(Args)]
pub struct PackArgs {
    /// ARM64 Linux Image.gz.
    #[arg(long)]
    pub kernel: PathBuf,
    /// Compiled TB371FC device tree.
    #[arg(long)]
    pub dtb: PathBuf,
    /// Compressed initramfs with Initium and the early boot modules.
    #[arg(long)]
    pub initramfs: PathBuf,
    /// Maximum image size in bytes, from the target boot_a partition.
    #[arg(long)]
    pub partition_size: u64,
    /// Filename inside roms/images/ for the verified image.
    #[arg(long, default_value = "boot.img")]
    pub output: PathBuf,
}

#[derive(Args)]
pub struct RamdiskArgs {
    /// Kernel gen_init_cpio executable.
    #[arg(long)]
    pub generator: PathBuf,
    /// CPIO manifest. Source paths are relative to the manifest.
    #[arg(long)]
    pub manifest: PathBuf,
    /// Filename inside roms/build/ for the compressed initramfs.
    #[arg(long, default_value = "initramfs.cpio.gz")]
    pub output: PathBuf,
}

#[derive(Args)]
pub struct UserspaceArgs {
    /// Arch Linux ARM profile to assemble.
    #[arg(long, value_enum, default_value = "system")]
    pub profile: ArchProfile,
    /// Prepared rootfs to check for required component executables.
    #[arg(long)]
    pub rootfs: Option<PathBuf>,
    /// Directory containing the local AArch64 packages to embed in an installer.
    #[arg(long)]
    pub local_packages: Option<PathBuf>,
    /// Directory name inside roms/build/. Defaults to archlinux-<profile>.
    #[arg(long)]
    pub output: Option<PathBuf>,
}

#[derive(Args)]
pub struct RootfsArgs {
    /// Prepared Arch Linux ARM rootfs tar archive.
    #[arg(long)]
    pub source: PathBuf,
    /// Nobscur modules archive rooted at usr/lib/modules/.
    #[arg(long)]
    pub modules: PathBuf,
    /// Exact kernel release used by the matching boot image.
    #[arg(long)]
    pub kernel_release: String,
    /// Prepared system userspace profile directory.
    #[arg(long)]
    pub userspace: Option<PathBuf>,
    /// Override the computed image capacity in MiB.
    #[arg(long)]
    pub size_mib: Option<u64>,
    /// Filename inside roms/images/ for the verified rootfs image.
    #[arg(long, default_value = "archlinux-tb371fc.img")]
    pub output: PathBuf,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ArchProfile {
    System,
    Installer,
}

impl ArchProfile {
    pub fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Installer => "installer",
        }
    }
}
