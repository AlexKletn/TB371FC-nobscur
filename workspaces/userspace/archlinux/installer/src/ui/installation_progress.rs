use obscur_kit::{ScreenData, ScreenRow};

use super::l10n::Localizer;

const STAGES: [(&str, &str); 6] = [
    ("Measure Arch Linux ARM mirrors", "install-stage-mirrors"),
    ("Resolve packages", "install-stage-resolve"),
    ("Check and expand F2FS", "install-stage-storage"),
    (
        "Download and install Arch Linux ARM packages",
        "install-stage-packages",
    ),
    (
        "Install Nobscur configuration and modules",
        "install-stage-nobscur",
    ),
    (
        "Configure account and regional settings",
        "install-stage-account",
    ),
];

#[derive(Default)]
pub(super) struct InstallationProgress {
    active: Option<usize>,
    finished: Option<bool>,
}

impl InstallationProgress {
    pub fn stages() -> impl Iterator<Item = &'static str> {
        STAGES.iter().map(|(command, _)| *command)
    }

    pub fn enter(&mut self, command: &str) -> bool {
        let Some(index) = Self::stages().position(|stage| stage == command) else {
            return false;
        };
        self.active = Some(index);
        true
    }

    pub fn finish(&mut self, success: bool) {
        self.finished = Some(success);
    }

    pub fn publish(&self, l10n: &Localizer, data: &ScreenData) {
        let done = if self.finished == Some(true) {
            STAGES.len()
        } else {
            self.active.unwrap_or_default()
        };
        let percent = 100.0 * done as f64 / STAGES.len() as f64;
        data.set("stage_fill", format!("width: {percent:.4}%;"));
        data.set(
            "stage_count",
            l10n.with_value("install-stage-count", &format!("{done}/{}", STAGES.len())),
        );
        let rows = STAGES
            .iter()
            .enumerate()
            .map(|(index, (_, key))| {
                let state = if index < done {
                    "done"
                } else if self.active == Some(index) && self.finished == Some(false) {
                    "failed"
                } else if self.active == Some(index) {
                    "active"
                } else {
                    "waiting"
                };
                [
                    ("id".into(), format!("install-stage-{index}").into()),
                    ("label".into(), l10n.text(key).into()),
                    (
                        "state".into(),
                        l10n.text(&format!("install-state-{state}")).into(),
                    ),
                    (
                        "class".into(),
                        format!("install-stage install-stage-{state}").into(),
                    ),
                ]
                .into_iter()
                .collect::<ScreenRow>()
            })
            .collect::<Vec<_>>();
        data.set_rows("stages", rows);
    }

    pub fn label(&self, l10n: &Localizer) -> String {
        self.active.map_or_else(
            || l10n.text("install-preparing"),
            |index| l10n.text(STAGES[index].1),
        )
    }
}

#[cfg(test)]
#[path = "installation_progress.tests.rs"]
mod tests;
