mod artifacts;
mod boot;
mod cli;
mod command;
mod kernel;
mod ramdisk;
mod rootfs;
mod rootfs_archive;
mod userspace;
mod userspace_overlay;
mod userspace_profile;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Stage};

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.stage {
        Stage::CheckPatches => kernel::check_patches(&cli.workspace),
        Stage::Kernel(mut args) => {
            args.output = artifacts::resolve_output(&cli.workspace, "build", &args.output)?;
            kernel::build(&cli.workspace, args)
        }
        Stage::Ramdisk(mut args) => {
            args.output = artifacts::resolve_output(&cli.workspace, "build", &args.output)?;
            ramdisk::build(args)
        }
        Stage::Userspace(args) => userspace::build(&cli.workspace, args),
        Stage::Rootfs(args) => rootfs::build(&cli.workspace, args),
        Stage::Pack(mut args) => {
            args.output = artifacts::resolve_output(&cli.workspace, "images", &args.output)?;
            boot::pack(args)
        }
    }
}
