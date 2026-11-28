use std::{collections::BTreeSet, fs, path::Path, process::Command};

use anyhow::{Context, Result, ensure};

use crate::{artifacts, cli::RootfsArgs, command::run, rootfs_archive};

const MIB: u64 = 1024 * 1024;
const LABEL: &str = "tb371fc-root";

pub(crate) fn build(workspace: &Path, args: RootfsArgs) -> Result<()> {
    let workspace = workspace.canonicalize()?;
    let profile = args
        .userspace
        .as_deref()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| workspace.join("roms/build/archlinux-system"));
    let profile = profile
        .canonicalize()
        .context("resolve prepared userspace profile")?;
    let release = &args.kernel_release;
    ensure!(
        !release.is_empty()
            && release.as_bytes()[0].is_ascii_digit()
            && release
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b".-+_".contains(&byte)),
        "invalid kernel release: {release}"
    );
    let packages =
        fs::read_to_string(profile.join("packages.txt")).context("read userspace package list")?;
    let fstab = fs::read_to_string(profile.join("overlay/etc/fstab"))
        .context("read system profile fstab")?;
    let root_source = format!("LABEL={LABEL}");
    ensure!(
        fstab.lines().any(|line| {
            let mut fields = line.split_whitespace();
            fields.next() == Some(root_source.as_str())
                && fields.next() == Some("/")
                && fields.next() == Some("f2fs")
        }),
        "system profile must mount {root_source} as an F2FS root"
    );
    let output = artifacts::resolve_output(&workspace, "images", &args.output)?;
    ensure!(
        !output.exists(),
        "output already exists: {}",
        output.display()
    );
    let stage = tempfile::tempdir_in(output.parent().context("output has no parent")?)?;
    let source = stage.path().join("rootfs.tar");
    rootfs_archive::normalize_rootfs(&args.source, &source)?;
    let modules = rootfs_archive::unpack_tar(&args.modules, &stage.path().join("modules.tar"))?;
    rootfs_archive::verify_module_paths(&modules, release)?;
    let overlay = stage.path().join("overlay.tar");
    rootfs_archive::pack_overlay(&profile.join("overlay"), &overlay)?;

    let mut capacity = match args.size_mib {
        Some(capacity) => capacity,
        None => rootfs_archive::capacity_mib(&[&source, &modules, &overlay])?,
    };
    let image = stage.path().join("rootfs.img");
    let mut attempts = 0;
    loop {
        let size = capacity
            .checked_mul(MIB)
            .filter(|size| *size > 0)
            .context("invalid image capacity")?;
        fs::File::create(&image)?.set_len(size)?;
        run(Command::new("mkfs.f2fs")
            .args(["-q", "-l", LABEL])
            .arg(&image))?;
        if populate(&image, &source, &modules, &overlay, release, &packages)? {
            break;
        }
        attempts += 1;
        ensure!(
            args.size_mib.is_none() && attempts < 4,
            "F2FS image ran out of space at {capacity} MiB"
        );
        let larger = (capacity + capacity.div_ceil(8)).next_multiple_of(4);
        eprintln!("F2FS image ran out of space at {capacity} MiB, retrying at {larger} MiB");
        capacity = larger;
    }
    run(Command::new("fsck.f2fs")
        .args(["--dry-run", "-N", "-f"])
        .arg(&image))?;
    fs::hard_link(&image, &output).with_context(|| format!("publish {}", output.display()))?;
    println!("{} ({capacity} MiB)", output.display());
    Ok(())
}

fn populate(
    image: &Path,
    source: &Path,
    modules: &Path,
    overlay: &Path,
    release: &str,
    packages: &str,
) -> Result<bool> {
    let module_index = format!("/usr/lib/modules/{release}/modules.dep.bin");
    let mut guestfish = Command::new("guestfish");
    guestfish
        .env("LIBGUESTFS_BACKEND", "direct")
        .env("LC_ALL", "C")
        .args(["--format=raw", "-a"])
        .arg(image)
        .args(["run", ":", "mount", "/dev/sda", "/"]);
    for archive in [source, modules, overlay] {
        guestfish
            .args([":", "tar-in"])
            .arg(archive)
            .args(["/", "xattrs:true", "acls:true"]);
    }
    let result = guestfish
        .args([
            ":",
            "is-file",
            &module_index,
            ":",
            "file",
            "/usr/lib/systemd/systemd",
        ])
        .args([":", "find", "/var/lib/pacman/local", ":", "umount-all"])
        .output()
        .context("start guestfish")?;
    let stderr = String::from_utf8_lossy(&result.stderr);
    if !result.status.success()
        && stderr.contains("tar_in:")
        && stderr.contains("No space left on device")
    {
        return Ok(false);
    }
    ensure!(
        result.status.success(),
        "populate F2FS image with guestfish: {}",
        stderr.trim(),
    );
    let stdout = String::from_utf8(result.stdout)?;
    let mut lines = stdout.lines();
    ensure!(
        lines.next() == Some("true"),
        "missing {module_index} in rootfs"
    );
    let systemd = lines.next().unwrap_or_default();
    ensure!(
        systemd.contains("ARM aarch64") && systemd.contains("ELF 64-bit"),
        "rootfs does not contain an ARM64 systemd executable: {systemd}"
    );
    let installed: BTreeSet<_> = lines.filter_map(package_name).collect();
    let missing: Vec<_> = packages
        .lines()
        .filter(|name| !installed.contains(name))
        .collect();
    ensure!(
        missing.is_empty(),
        "rootfs is missing packages: {}",
        missing.join(", ")
    );
    Ok(true)
}

fn package_name(entry: &str) -> Option<&str> {
    let versioned_name = entry.trim_start_matches('/').strip_suffix("/desc")?;
    let (name_and_version, _) = versioned_name.rsplit_once('-')?;
    let (name, _) = name_and_version.rsplit_once('-')?;
    Some(name)
}
