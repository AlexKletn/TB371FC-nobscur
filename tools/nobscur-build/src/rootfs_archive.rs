use std::{
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result, ensure};

use crate::{command::run, userspace_profile::verify_relative_path};

pub(crate) fn normalize_rootfs(source: &Path, destination: &Path) -> Result<()> {
    let source = source.canonicalize()?;
    ensure!(
        source.is_file(),
        "archive must be a file: {}",
        source.display()
    );
    let mut inclusion = std::ffi::OsString::from("@");
    inclusion.push(source);
    // Arch Linux ARM uses libarchive PAX xattrs. The appliance extracts with GNU tar.
    run(Command::new("bsdtar")
        .args(["--format", "pax", "--options", "xattrheader=SCHILY", "-cf"])
        .arg(destination)
        .arg(inclusion))
}

pub(crate) fn unpack_tar(source: &Path, destination: &Path) -> Result<PathBuf> {
    let source = source.canonicalize()?;
    ensure!(
        source.is_file(),
        "archive must be a file: {}",
        source.display()
    );
    let decompressor = match source.extension().and_then(|extension| extension.to_str()) {
        Some("tar") => return Ok(source),
        Some("gz") => "gzip",
        Some("xz") => "xz",
        Some("zst") => "zstd",
        _ => anyhow::bail!("expected a tar archive: {}", source.display()),
    };
    let tar = File::create(destination)?;
    run(Command::new(decompressor)
        .args(["-dc", "--"])
        .arg(source)
        .stdout(Stdio::from(tar)))?;
    Ok(destination.to_owned())
}

pub(crate) fn verify_module_paths(archive: &Path, release: &str) -> Result<()> {
    let contents = Command::new("tar")
        .args(["--quoting-style=escape", "-tf"])
        .arg(archive)
        .output()
        .context("list module archive")?;
    ensure!(
        contents.status.success(),
        "cannot list module archive: {}",
        String::from_utf8_lossy(&contents.stderr).trim()
    );
    let prefix = Path::new("usr/lib/modules").join(release);
    let mut has_index = false;
    let mut has_module = false;
    for entry in std::str::from_utf8(&contents.stdout)?.lines() {
        let path = Path::new(entry.strip_prefix("./").unwrap_or(entry));
        verify_relative_path(path)?;
        ensure!(
            path.starts_with(&prefix),
            "module archive entry {} is outside {}",
            path.display(),
            prefix.display()
        );
        has_index |= path == prefix.join("modules.dep.bin");
        has_module |= path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                [".ko", ".ko.gz", ".ko.xz", ".ko.zst"]
                    .iter()
                    .any(|suffix| name.ends_with(suffix))
            });
    }
    ensure!(has_index, "missing modules.dep.bin for {release}");
    ensure!(
        has_module,
        "module archive contains no kernel modules for {release}"
    );
    Ok(())
}

pub(crate) fn pack_overlay(source: &Path, destination: &Path) -> Result<()> {
    ensure!(
        source.is_dir(),
        "overlay is not a directory: {}",
        source.display()
    );
    run(Command::new("tar")
        .args(["--numeric-owner", "--owner=0", "--group=0", "-C"])
        .arg(source)
        .arg("-cf")
        .arg(destination)
        .arg("."))
}

pub(crate) fn capacity_mib(archives: &[&Path]) -> Result<u64> {
    const MIB: u64 = 1024 * 1024;
    const BLOCK_BYTES: u64 = 4096;
    let mut blocks = 0u64;
    for archive in archives {
        let list = Command::new("tar")
            .args(["--numeric-owner", "--quoting-style=escape", "-tvf"])
            .arg(archive)
            .output()
            .with_context(|| format!("list {}", archive.display()))?;
        ensure!(
            list.status.success(),
            "cannot list {}: {}",
            archive.display(),
            String::from_utf8_lossy(&list.stderr).trim()
        );
        for entry in String::from_utf8_lossy(&list.stdout).lines() {
            let data_blocks = if entry.starts_with('-') {
                entry
                    .split_whitespace()
                    .nth(2)
                    .context("missing tar entry size")?
                    .parse::<u64>()
                    .context("invalid tar entry size")?
                    .div_ceil(BLOCK_BYTES)
            } else {
                0
            };
            // Small files and directories still use space in the F2FS node area.
            blocks = blocks
                .checked_add(data_blocks + 1)
                .context("rootfs archives are too large")?;
        }
    }
    let payload = blocks.div_ceil(MIB / BLOCK_BYTES);
    let with_reserve = payload + payload.div_ceil(12) + 32;
    Ok(with_reserve.max(64).next_multiple_of(4))
}
