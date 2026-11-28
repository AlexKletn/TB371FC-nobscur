use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

use crate::userspace_profile::verify_relative_path;

#[derive(Default)]
pub(crate) struct UserspaceOverlay {
    files: BTreeMap<PathBuf, PathBuf>,
}

impl UserspaceOverlay {
    pub fn add(&mut self, directory: &Path, path: &Path, replace: bool) -> Result<()> {
        verify_relative_path(path)?;
        // Normalize spelling so equivalent paths have the same collision key.
        let path: PathBuf = path.components().collect();
        ensure!(
            !path.starts_with("run") && path.extension().is_none_or(|extension| extension != "md"),
            "userspace file is not part of a persistent rootfs: {}",
            path.display()
        );
        let directory = directory
            .canonicalize()
            .with_context(|| format!("resolve {}", directory.display()))?;
        let source = directory.join(&path);
        let resolved = source
            .canonicalize()
            .with_context(|| format!("resolve {}", source.display()))?;
        ensure!(
            resolved.starts_with(&directory) && resolved.is_file(),
            "userspace source must resolve to a file inside {}: {}",
            directory.display(),
            source.display()
        );

        match self.files.get(&path) {
            Some(previous) if !replace => {
                ensure!(
                    same_file(previous, &source)?,
                    "conflicting userspace file /{} from {} and {}",
                    path.display(),
                    previous.display(),
                    source.display()
                );
                return Ok(());
            }
            None => ensure!(
                !replace,
                "no previous userspace file /{} to replace",
                path.display()
            ),
            Some(_) => {}
        }

        for ancestor in path.ancestors().skip(1) {
            if let Some(previous) = self.files.get(ancestor) {
                anyhow::bail!(
                    "userspace path /{} traverses file {}",
                    path.display(),
                    previous.display()
                );
            }
        }
        if let Some((existing_path, previous)) = self
            .files
            .range(path.clone()..)
            .find(|(candidate, _)| candidate.as_path() != path && candidate.starts_with(&path))
        {
            anyhow::bail!(
                "userspace file {} would replace a directory containing /{} from {}",
                source.display(),
                existing_path.display(),
                previous.display()
            );
        }
        self.files.insert(path, source);
        Ok(())
    }

    pub fn write(&self, directory: &Path) -> Result<()> {
        fs::create_dir(directory)?;
        for (path, source) in &self.files {
            let destination = directory.join(path);
            fs::create_dir_all(destination.parent().context("overlay file has no parent")?)?;
            if source.symlink_metadata()?.is_symlink() {
                let target = fs::read_link(source)?;
                ensure!(
                    target.is_relative(),
                    "userspace symlink must be relative: {}",
                    source.display()
                );
                symlink(target, &destination)?;
            } else {
                fs::copy(source, &destination)
                    .with_context(|| format!("copy {}", source.display()))?;
            }
        }

        for (path, source) in &self.files {
            if source.symlink_metadata()?.is_symlink() {
                let resolved = directory.join(path).canonicalize().with_context(|| {
                    format!(
                        "userspace symlink /{} needs its target in the overlay",
                        path.display()
                    )
                })?;
                ensure!(
                    resolved.starts_with(directory),
                    "userspace symlink /{} escapes the overlay",
                    path.display()
                );
            }
        }
        Ok(())
    }
}

fn same_file(first: &Path, second: &Path) -> Result<bool> {
    match (first.symlink_metadata()?, second.symlink_metadata()?) {
        (first_meta, second_meta) if first_meta.is_symlink() && second_meta.is_symlink() => {
            Ok(fs::read_link(first)? == fs::read_link(second)?)
        }
        (first_meta, second_meta) if first_meta.is_file() && second_meta.is_file() => Ok(
            first_meta.permissions().mode() == second_meta.permissions().mode()
                && first_meta.len() == second_meta.len()
                && fs::read(first)? == fs::read(second)?,
        ),
        _ => Ok(false),
    }
}
