use std::{fs, path::Path};

use obscur_kit::{ScreenRow, view::view::ViewValue};

pub(super) fn rows(demo: bool) -> Vec<ScreenRow> {
    let cmdline = if demo {
        "androidboot.slot_suffix=_b".into()
    } else {
        fs::read_to_string("/proc/cmdline").unwrap_or_default()
    };
    let active = cmdline
        .split_whitespace()
        .find_map(|option| option.strip_prefix("androidboot.slot_suffix=_"));
    ["a", "b"]
        .into_iter()
        .filter_map(|slot| {
            let name = format!("boot_{slot}");
            let bytes = if demo {
                96 * 1024 * 1024
            } else {
                bytes(&name)?
            };
            Some(
                [
                    ("id".into(), ViewValue::from(name)),
                    (
                        "size".into(),
                        ViewValue::from(format!("{} MiB", bytes / (1024 * 1024))),
                    ),
                    ("active".into(), ViewValue::from(active == Some(slot))),
                ]
                .into_iter()
                .collect(),
            )
        })
        .collect()
}

fn bytes(label: &str) -> Option<u64> {
    let device = fs::canonicalize(Path::new("/dev/disk/by-partlabel").join(label)).ok()?;
    let sys = Path::new("/sys/class/block").join(device.file_name()?);
    fs::read_to_string(sys.join("size"))
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?
        .checked_mul(512)
}
