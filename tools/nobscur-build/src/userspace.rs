use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use anyhow::{Context, Result, ensure};
use rustix::fs::{CWD, RenameFlags, renameat_with};

use crate::{
    artifacts, cli::UserspaceArgs, userspace_overlay::UserspaceOverlay,
    userspace_profile::UserspaceProfile,
};

pub(crate) fn build(workspace: &Path, args: UserspaceArgs) -> Result<()> {
    let workspace = workspace.canonicalize()?;
    let archlinux = workspace.join("workspaces/userspace/archlinux");
    let profile_name = args.profile.name();
    let profile = UserspaceProfile::read(
        &archlinux
            .join("profiles")
            .join(format!("{profile_name}.toml")),
    )?;
    let packages = profile.packages(&archlinux.join("packages"))?;
    let rootfs = args.rootfs.as_deref().map(Path::canonicalize).transpose()?;
    if let Some(rootfs) = &rootfs {
        ensure!(
            rootfs.is_dir(),
            "rootfs must be a directory: {}",
            rootfs.display()
        );
    }

    let mut overlay = UserspaceOverlay::default();
    for path in &profile.overlay {
        overlay.add(&archlinux.join("overlay"), path, false)?;
    }
    let components = workspace.join("workspaces/components");
    for fragment in &profile.fragments {
        fragment.verify(&packages, rootfs.as_deref())?;
        let configs = components
            .join(&fragment.component)
            .join("device-specific/configs");
        overlay.add(&configs, &fragment.path, fragment.replace)?;
    }

    let default_output = format!("archlinux-{profile_name}");
    let name = args
        .output
        .as_deref()
        .unwrap_or_else(|| Path::new(&default_output));
    let output = artifacts::resolve_output(&workspace, "build", name)?;
    let staging = tempfile::tempdir_in(output.parent().context("output has no parent")?)?;
    overlay.write(&staging.path().join("overlay"))?;
    let packages = packages
        .into_iter()
        .map(|package| package + "\n")
        .collect::<String>();
    fs::write(staging.path().join("packages.txt"), packages)?;
    fs::set_permissions(staging.path(), fs::Permissions::from_mode(0o755))?;
    renameat_with(CWD, staging.path(), CWD, &output, RenameFlags::NOREPLACE)
        .with_context(|| format!("publish {}", output.display()))?;
    println!("{}", output.display());
    Ok(())
}
