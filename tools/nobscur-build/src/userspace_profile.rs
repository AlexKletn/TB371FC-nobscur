use std::{
    collections::BTreeSet,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UserspaceProfile {
    pub package_lists: Vec<PathBuf>,
    #[serde(default)]
    pub overlay: Vec<PathBuf>,
    #[serde(default)]
    pub fragments: Vec<Fragment>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fragment {
    pub component: String,
    pub path: PathBuf,
    #[serde(default)]
    pub packages: Vec<String>,
    #[serde(default)]
    pub executables: Vec<PathBuf>,
    #[serde(default)]
    pub replace: bool,
}

impl UserspaceProfile {
    pub fn read(path: &Path) -> Result<Self> {
        let profile =
            fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        toml::from_str(&profile).with_context(|| format!("parse {}", path.display()))
    }

    pub fn packages(&self, directory: &Path) -> Result<BTreeSet<String>> {
        let mut packages = BTreeSet::new();
        for name in &self.package_lists {
            ensure!(
                name.file_name() == Some(name.as_os_str()),
                "invalid package list name: {}",
                name.display()
            );
            let list = directory.join(name);
            let contents =
                fs::read_to_string(&list).with_context(|| format!("read {}", list.display()))?;
            for line in contents.lines() {
                let package = line.split('#').next().unwrap_or_default().trim();
                if package.is_empty() {
                    continue;
                }
                ensure!(
                    !package.starts_with('-')
                        && package.bytes().all(|byte| {
                            byte.is_ascii_alphanumeric() || b"@._+-".contains(&byte)
                        }),
                    "invalid package name in {}: {package}",
                    list.display()
                );
                packages.insert(package.to_owned());
            }
        }
        ensure!(!packages.is_empty(), "profile selects no packages");
        Ok(packages)
    }
}

impl Fragment {
    pub fn verify(&self, packages: &BTreeSet<String>, rootfs: Option<&Path>) -> Result<()> {
        let component = Path::new(&self.component);
        ensure!(
            component.file_name() == Some(component.as_os_str()),
            "invalid component name: {}",
            self.component
        );
        for package in &self.packages {
            ensure!(
                packages.contains(package),
                "{}/{} requires package {package}",
                self.component,
                self.path.display()
            );
        }
        for executable in &self.executables {
            let rootfs = rootfs.with_context(|| {
                format!(
                    "{}/{} requires {} in a prepared --rootfs",
                    self.component,
                    self.path.display(),
                    executable.display()
                )
            })?;
            let relative = executable.strip_prefix("/").with_context(|| {
                format!(
                    "expected absolute executable path: {}",
                    executable.display()
                )
            })?;
            verify_relative_path(relative)?;
            let installed = rootfs.join(relative).canonicalize().with_context(|| {
                format!(
                    "missing required rootfs executable {}",
                    executable.display()
                )
            })?;
            let metadata = installed.metadata()?;
            ensure!(
                installed.starts_with(rootfs)
                    && metadata.is_file()
                    && metadata.permissions().mode() & 0o111 != 0,
                "invalid rootfs executable {}",
                executable.display()
            );
        }
        Ok(())
    }
}

pub(crate) fn verify_relative_path(path: &Path) -> Result<()> {
    let mut components = path.components().peekable();
    ensure!(
        components.peek().is_some()
            && components.all(|component| matches!(component, Component::Normal(_))),
        "invalid relative path: {}",
        path.display()
    );
    Ok(())
}
