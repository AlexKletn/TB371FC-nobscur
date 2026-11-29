use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use anyhow::{Context, Result, ensure};
use rustix::fs::{CWD, RenameFlags, renameat_with};

use crate::{
    artifacts,
    cli::{ArchProfile, UserspaceArgs},
    userspace_overlay::UserspaceOverlay,
    userspace_profile::UserspaceProfile,
};

pub(crate) fn build(workspace: &Path, args: UserspaceArgs) -> Result<()> {
    let workspace = workspace.canonicalize()?;
    let archlinux = workspace.join("workspaces/userspace/archlinux");
    let profile_name = args.profile.name();
    let rootfs = args.rootfs.as_deref().map(Path::canonicalize).transpose()?;
    if let Some(rootfs) = &rootfs {
        ensure!(
            rootfs.is_dir(),
            "rootfs must be a directory: {}",
            rootfs.display()
        );
    }

    let default_output = format!("archlinux-{profile_name}");
    let name = args
        .output
        .as_deref()
        .unwrap_or_else(|| Path::new(&default_output));
    let output = artifacts::resolve_output(&workspace, "build", name)?;
    let staging = tempfile::tempdir_in(output.parent().context("output has no parent")?)?;
    prepare_profile(
        &workspace,
        &archlinux,
        profile_name,
        rootfs.as_deref(),
        staging.path(),
    )?;
    if matches!(args.profile, ArchProfile::Installer) {
        let system = staging.path().join("overlay/usr/share/nobscur/system");
        fs::create_dir_all(&system)?;
        prepare_profile(&workspace, &archlinux, "system", None, &system)?;
        if let Some(packages) = &args.local_packages {
            embed_local_packages(packages, &system.join("local-packages"))?;
        }
    } else {
        ensure!(
            args.local_packages.is_none(),
            "--local-packages requires the installer profile"
        );
    }
    fs::set_permissions(staging.path(), fs::Permissions::from_mode(0o755))?;
    renameat_with(CWD, staging.path(), CWD, &output, RenameFlags::NOREPLACE)
        .with_context(|| format!("publish {}", output.display()))?;
    println!("{}", output.display());
    Ok(())
}

fn embed_local_packages(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination)?;
    let entries = fs::read_dir(source)?.collect::<std::io::Result<Vec<_>>>()?;
    for name in [
        "obscur-virtual-keyboard",
        "evntwire",
        "feeling-relay",
        "nobscur-audio",
    ] {
        let prefix = format!("{name}-");
        let matches = entries
            .iter()
            .filter(|entry| {
                entry.file_name().to_str().is_some_and(|file| {
                    file.starts_with(&prefix) && file.ends_with("-aarch64.pkg.tar.zst")
                })
            })
            .collect::<Vec<_>>();
        ensure!(
            matches.len() == 1,
            "expected one AArch64 package for {name}"
        );
        let entry = matches[0];
        ensure!(
            entry.file_type()?.is_file(),
            "{} is not a package file",
            entry.path().display()
        );
        fs::copy(entry.path(), destination.join(entry.file_name()))?;
    }
    Ok(())
}

fn prepare_profile(
    workspace: &Path,
    archlinux: &Path,
    profile_name: &str,
    rootfs: Option<&Path>,
    destination: &Path,
) -> Result<()> {
    let profile = UserspaceProfile::read(
        &archlinux
            .join("profiles")
            .join(format!("{profile_name}.toml")),
    )?;
    let packages = profile.packages(&archlinux.join("packages"))?;
    let mut overlay = UserspaceOverlay::default();
    for path in &profile.overlay {
        overlay.add(&archlinux.join("overlay"), path, false)?;
    }
    let components = workspace.join("workspaces/components");
    for fragment in &profile.fragments {
        fragment.verify(&packages, rootfs)?;
        let configs = components
            .join(&fragment.component)
            .join("device-specific/configs");
        overlay.add(&configs, &fragment.path, fragment.replace)?;
    }

    overlay.write(&destination.join("overlay"))?;
    let packages = packages
        .into_iter()
        .map(|package| package + "\n")
        .collect::<String>();
    fs::write(destination.join("packages.txt"), packages)?;
    Ok(())
}
