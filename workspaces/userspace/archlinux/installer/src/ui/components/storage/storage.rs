use std::cell::Cell;

use obscur_kit::{OkuiScreen, ScreenData, ScreenError, view::view::View};

use crate::ui::l10n::Localizer;

use super::{boot_slots, userdata::Userdata};

const GIB: u64 = 1_073_741_824;
const ARCH_ROOT: &str = "/userspace/archlinux";
const ANDROID_ROOT: &str = "/userspace/android";

pub(crate) struct Storage {
    screen: OkuiScreen,
    target: Option<Userdata>,
    data: ScreenData,
    android_selected: Cell<bool>,
}

impl Storage {
    pub fn new(l10n: &Localizer, demo: bool) -> Result<Self, ScreenError> {
        let target = if demo {
            Some(Userdata::demo())
        } else {
            Userdata::read()
        };
        let data = ScreenData::new();
        data.set("target_missing", target.is_none());
        data.set("target_found", target.is_some());
        data.set(
            "has_root_size",
            target
                .as_ref()
                .and_then(|target| target.root_fs_bytes)
                .is_some(),
        );
        if let Some(target) = &target {
            data.set("target_device", target.device.as_str());
            data.set("partition_size", gib(target.partition_bytes));
            if let Some(bytes) = target.root_fs_bytes {
                data.set("current_size", gib(bytes));
            }
        }
        let disk = target.as_ref().and_then(|target| target.disk.as_ref());
        data.set("has_disk_map", disk.is_some());
        data.set(
            "has_super",
            disk.is_some_and(|disk| disk.super_partition.is_some()),
        );
        if let Some(disk) = disk {
            data.set(
                "disk_title",
                format!("{} · {}", disk.device, gib(disk.total_bytes)),
            );
            data.set("userdata_style", disk.segment_style(disk.userdata));
            data.set("other_size", gib(disk.other_bytes()));
            if let Some(extent) = disk.super_partition {
                data.set("super_style", disk.segment_style(extent));
                data.set("super_size", gib(extent.1));
            }
        }
        let boot = boot_slots::rows(demo);
        data.set("has_boot_slots", !boot.is_empty());
        data.set_rows("boot_slots", boot);
        data.set("plan_android", false);
        data.set("drag_android_style", "");
        data.set("plan_track_class", "storage-track storage-plan-track");
        data.set("arch_root", ARCH_ROOT);
        data.set("android_root", ANDROID_ROOT);
        let screen = l10n.compile(include_str!("storage.okui"), data.clone())?;
        Ok(Self {
            screen,
            target,
            data,
            android_selected: Cell::default(),
        })
    }

    pub fn view(&self) -> View {
        self.screen.view()
    }

    pub fn bind(self: &std::rc::Rc<Self>, app: obscur_kit::App) -> obscur_kit::App {
        super::storage_drag::bind(app, self)
    }

    pub(super) fn set_android(&self, included: bool) {
        if self.target.is_some() {
            self.android_selected.set(included);
            self.data.set("plan_android", included);
        }
    }

    pub(super) fn mark_drop(&self, over: bool, drag: Option<(f32, f32)>) {
        let style = drag.map_or_else(String::new, |(x, y)| {
            format!("position: relative; z-index: 3; transform: translate({x:.2}px, {y:.2}px);")
        });
        self.data.set("drag_android_style", style);
        self.data.set(
            "plan_track_class",
            if over {
                "storage-track storage-plan-track storage-drop-ready"
            } else {
                "storage-track storage-plan-track"
            },
        );
    }

    pub fn includes_android(&self) -> bool {
        self.android_selected.get()
    }

    pub fn summary(&self) -> Option<String> {
        let target = self.target.as_ref()?;
        let mut summary = format!(
            "userdata · F2FS · {} · {ARCH_ROOT}",
            gib(target.partition_bytes)
        );
        if self.android_selected.get() {
            summary.push_str(" · ");
            summary.push_str(ANDROID_ROOT);
        }
        Some(summary)
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.2} GiB", bytes as f64 / GIB as f64)
}

#[cfg(test)]
#[path = "storage.tests.rs"]
mod tests;
