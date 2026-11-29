use std::{fs, path::Path, process::Command};

use super::disk_layout::DiskLayout;

const PARTITION: &str = "/dev/disk/by-partlabel/userdata";
const SYS_BLOCK: &str = "/sys/class/block";
const SECTOR_BYTES: u64 = 512;

pub(super) struct Userdata {
    pub device: String,
    pub partition_bytes: u64,
    pub root_fs_bytes: Option<u64>,
    pub disk: Option<DiskLayout>,
}

impl Userdata {
    pub(super) fn read() -> Option<Self> {
        let path = fs::canonicalize(PARTITION).ok()?;
        let name = path.file_name()?;
        let sys = Path::new(SYS_BLOCK).join(name);
        if !sys.join("partition").is_file() {
            return None;
        }
        let sectors: u64 = fs::read_to_string(sys.join("size"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let partition_bytes = sectors
            .checked_mul(SECTOR_BYTES)
            .filter(|&bytes| bytes > 0)?;
        let device_number = fs::read_to_string(sys.join("dev")).ok()?;
        let mounted_root = fs::read_to_string("/proc/self/mountinfo")
            .ok()
            .is_some_and(|table| root_is_f2fs(&table, device_number.trim()));
        Some(Self {
            device: path.to_str()?.into(),
            partition_bytes,
            root_fs_bytes: mounted_root.then(root_size_bytes).flatten(),
            disk: DiskLayout::read(&sys),
        })
    }

    pub(super) fn demo() -> Self {
        Self {
            device: "/dev/sda15".into(),
            partition_bytes: 240_130_011_136,
            root_fs_bytes: Some(2_652_897_280),
            disk: Some(DiskLayout::demo()),
        }
    }
}

fn root_is_f2fs(table: &str, device: &str) -> bool {
    table.lines().any(|entry| {
        let Some((mount, filesystem)) = entry.split_once(" - ") else {
            return false;
        };
        let mut fields = mount.split_whitespace();
        fields.nth(2) == Some(device)
            && fields.nth(1) == Some("/")
            && filesystem.split_whitespace().next() == Some("f2fs")
    })
}

fn root_size_bytes() -> Option<u64> {
    let output = Command::new("df")
        .args(["-B1", "--output=size", "/"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    std::str::from_utf8(&output.stdout)
        .ok()?
        .split_whitespace()
        .last()?
        .parse()
        .ok()
}

#[cfg(test)]
#[path = "userdata.tests.rs"]
mod tests;
