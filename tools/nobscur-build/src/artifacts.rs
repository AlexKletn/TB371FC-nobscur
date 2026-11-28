use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

pub(crate) fn resolve_output(workspace: &Path, directory: &str, name: &Path) -> Result<PathBuf> {
    ensure!(
        name.file_name() == Some(name.as_os_str()),
        "output must be a single name inside roms/{directory}/: {}",
        name.display()
    );

    let roms = workspace.canonicalize()?.join("roms");
    create_artifact_directory(&roms)?;
    let directory = roms.join(directory);
    create_artifact_directory(&directory)?;
    Ok(directory.join(name))
}

fn create_artifact_directory(directory: &Path) -> Result<()> {
    match fs::create_dir(directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => {
            return Err(error).with_context(|| format!("create {}", directory.display()));
        }
    }
    ensure!(
        fs::symlink_metadata(directory)?.is_dir(),
        "artifact directory must be a real directory: {}",
        directory.display()
    );
    Ok(())
}
