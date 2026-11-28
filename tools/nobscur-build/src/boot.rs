use std::{fs, io::Read, path::Path, process::Command};

use anyhow::{Context, Result, ensure};

use crate::{cli::PackArgs, command::run};

pub fn pack(args: PackArgs) -> Result<()> {
    check_magic(&args.kernel, &[0x1f, 0x8b])?;
    check_magic(&args.dtb, &[0xd0, 0x0d, 0xfe, 0xed])?;
    ensure!(
        fs::metadata(&args.initramfs)?.len() > 0,
        "initramfs is empty"
    );
    ensure!(args.partition_size > 0, "partition size must be positive");

    let parent = args.output.parent().context("output has no parent")?;
    ensure!(
        !args.output.exists(),
        "output already exists: {}",
        args.output.display()
    );
    let stage = tempfile::tempdir_in(parent).context("create image staging directory")?;
    let image = stage.path().join("boot.img");
    run(Command::new("mkbootimg")
        .arg("--kernel")
        .arg(&args.kernel)
        .arg("--dtb")
        .arg(&args.dtb)
        .arg("--ramdisk")
        .arg(&args.initramfs)
        .args([
            "--header_version",
            "2",
            "--base",
            "0",
            "--kernel_offset",
            "0x8000",
            "--ramdisk_offset",
            "0x4000000",
            "--tags_offset",
            "0x100",
            "--dtb_offset",
            "0x8000000",
            "--pagesize",
            "4096",
        ])
        .arg("--output")
        .arg(&image))?;

    let size = fs::metadata(&image)?.len();
    ensure!(
        size <= args.partition_size,
        "boot image is {size} bytes, boot_a holds {} bytes",
        args.partition_size
    );

    let unpacked = stage.path().join("unpacked");
    run(Command::new("unpack_bootimg")
        .arg("--boot_img")
        .arg(&image)
        .arg("--out")
        .arg(&unpacked))?;
    for (name, source) in [
        ("kernel", &args.kernel),
        ("dtb", &args.dtb),
        ("ramdisk", &args.initramfs),
    ] {
        ensure!(
            same_contents(source, &unpacked.join(name))?,
            "boot image {name} differs from its input"
        );
    }

    fs::hard_link(&image, &args.output)
        .with_context(|| format!("publish {}", args.output.display()))?;
    println!("{} ({size} bytes)", args.output.display());
    Ok(())
}

fn check_magic(path: &Path, expected: &[u8]) -> Result<()> {
    let mut actual = vec![0; expected.len()];
    fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut actual))
        .with_context(|| format!("read header of {}", path.display()))?;
    ensure!(
        actual == expected,
        "unrecognized format: {}",
        path.display()
    );
    Ok(())
}

fn same_contents(left: &Path, right: &Path) -> Result<bool> {
    let mut left = fs::File::open(left)?;
    let mut right = fs::File::open(right)?;
    let mut remaining = left.metadata()?.len();
    if remaining != right.metadata()?.len() {
        return Ok(false);
    }
    let mut left_block = [0; 8192];
    let mut right_block = [0; 8192];
    while remaining > 0 {
        let size = remaining.min(left_block.len() as u64) as usize;
        left.read_exact(&mut left_block[..size])?;
        right.read_exact(&mut right_block[..size])?;
        if left_block[..size] != right_block[..size] {
            return Ok(false);
        }
        remaining -= size as u64;
    }
    Ok(true)
}
