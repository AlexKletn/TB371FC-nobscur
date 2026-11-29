use std::{fs, path::Path};

const SECTOR_BYTES: u64 = 512;

pub(super) struct DiskLayout {
    pub device: String,
    pub total_bytes: u64,
    pub userdata: (u64, u64),
    pub super_partition: Option<(u64, u64)>,
}

impl DiskLayout {
    pub fn read(partition: &Path) -> Option<Self> {
        let partition = partition.canonicalize().ok()?;
        let disk = partition.parent()?;
        let total_bytes = read_bytes(&disk.join("size"))?;
        let userdata = read_extent(&partition, total_bytes)?;
        let super_partition = fs::read_dir(disk)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .find(|path| {
                path.join("partition").is_file()
                    && fs::read_to_string(path.join("uevent"))
                        .is_ok_and(|text| text.lines().any(|line| line == "PARTNAME=super"))
            })
            .and_then(|path| read_extent(&path, total_bytes));
        Some(Self {
            device: format!("/dev/{}", disk.file_name()?.to_str()?),
            total_bytes,
            userdata,
            super_partition,
        })
    }

    pub fn demo() -> Self {
        Self {
            device: "/dev/sda".into(),
            total_bytes: 253_679_894_528,
            userdata: (13_549_862_912, 240_130_011_136),
            super_partition: Some((35_684_352, 12_884_901_888)),
        }
    }

    pub fn other_bytes(&self) -> u64 {
        self.total_bytes
            .saturating_sub(self.userdata.1)
            .saturating_sub(self.super_partition.map_or(0, |(_, size)| size))
    }

    pub fn segment_style(&self, (start, length): (u64, u64)) -> String {
        let scale = 100.0 / self.total_bytes as f64;
        format!(
            "left: {:.6}%; width: {:.6}%;",
            start as f64 * scale,
            length as f64 * scale
        )
    }
}

fn read_extent(path: &Path, limit: u64) -> Option<(u64, u64)> {
    let start = read_bytes(&path.join("start"))?;
    let size = read_bytes(&path.join("size"))?;
    (size > 0 && start.checked_add(size)? <= limit).then_some((start, size))
}

fn read_bytes(path: &Path) -> Option<u64> {
    fs::read_to_string(path)
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?
        .checked_mul(SECTOR_BYTES)
}
