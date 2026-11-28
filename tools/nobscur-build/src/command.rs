use std::process::Command;

use anyhow::{Context, Result, ensure};

pub fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("start {command:?}"))?;
    ensure!(status.success(), "{command:?} exited with {status}");
    Ok(())
}
