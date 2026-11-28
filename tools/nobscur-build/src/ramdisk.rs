use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};

use crate::{cli::RamdiskArgs, command::run};

pub fn build(args: RamdiskArgs) -> Result<()> {
    let manifest = args
        .manifest
        .canonicalize()
        .context("resolve initramfs manifest")?;
    let generator = args
        .generator
        .canonicalize()
        .context("resolve gen_init_cpio")?;
    let parent = manifest.parent().context("manifest has no parent")?;

    let archive = tempfile::tempfile()?;
    run(Command::new(generator)
        .current_dir(parent)
        .args(["-t", "0"])
        .arg(&manifest)
        .stdout(Stdio::from(archive.try_clone()?)))?;
    ensure!(
        archive.metadata()?.len() > 0,
        "gen_init_cpio produced an empty archive"
    );
    use std::io::Seek;
    (&archive).rewind()?;

    let output_parent = args.output.parent().context("output has no parent")?;
    let compressed = tempfile::NamedTempFile::new_in(output_parent)?;
    run(Command::new("gzip")
        .args(["-n", "-9", "-c"])
        .stdin(Stdio::from(archive))
        .stdout(Stdio::from(compressed.reopen()?)))?;
    compressed
        .persist_noclobber(&args.output)
        .with_context(|| format!("publish {}", args.output.display()))?;
    println!("{}", args.output.display());
    Ok(())
}
