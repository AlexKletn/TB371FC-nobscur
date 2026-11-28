//! Желаемое состояние обработки. Им владеет служба и никто больше.
//!
//! ⚠️ Здесь **желаемое**, а не то, что сейчас в плагине. Разница существенная:
//! плагин может пересоздаться, PipeWire - перезапуститься, значения - слететь.
//! Желаемое от этого не меняется, и служба возвращает плагин к нему.
//!
//! ⚠️ Пределы и имена берутся у самого плагина (`sonare::ports`), а не
//! переписываются. Служба принимает только то, что плагин знает, и приводит
//! величины к объявленным пределам - собеседник может прислать что угодно.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sonare_ladspa::Kind;
use sonare_ports::ports;

/// Желаемое состояние.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    bypassed: bool,
    /// Включено ли наведение по содержимому.
    ///
    /// ⚠️ Здесь, а не в ручках плагина: наведение живёт в СЛУЖБЕ - только она
    /// видит, какие потоки играют. Плагин о приложениях не знает ничего.
    steered: bool,
    values: BTreeMap<String, f32>,
}

impl Default for State {
    /// Всё в нуле, обработка включена.
    fn default() -> Self {
        let values = ports::descriptor()
            .ports
            .into_iter()
            // ⚠️ Производные величины сюда НЕ попадают: их задаёт служба из
            // железа, а не человек. Держи мы их как желаемое - служба
            // затирала бы собственный же расчёт.
            .filter(|p| p.kind == Kind::Control && !ports::DERIVED.contains(&p.name))
            .map(|p| (p.name.to_string(), 0.0))
            .collect();

        Self {
            bypassed: false,
            steered: false,
            values,
        }
    }
}

impl State {
    pub fn bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn steered(&self) -> bool {
        self.steered
    }

    pub fn set_steering(&mut self, steered: bool) {
        self.steered = steered;
    }

    /// Выставить величину. `false`, если имя незнакомо.
    ///
    /// ⚠️ Величина приводится к объявленным пределам: собеседник не обязан их
    /// соблюдать, а плагин от бессмысленного значения замолчал бы.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        if !value.is_finite() {
            return false;
        }
        let Some(slot) = self.values.get_mut(name) else {
            return false;
        };

        *slot = match limits(name) {
            Some((from, to)) => value.clamp(from, to),
            None => value,
        };
        true
    }

    /// Всё в ноль. Обхода не касается: это про обработку, а не про режим.
    pub fn reset(&mut self) {
        for z in self.values.values_mut() {
            *z = 0.0;
        }
    }

    /// Величины в порядке имён.
    pub fn list(&self) -> Vec<(String, f32)> {
        self.values.iter().map(|(i, z)| (i.clone(), *z)).collect()
    }

    /* ── сохранение ──────────────────────────────────────────────────────── */

    /// Где хранится между запусками.
    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        base.join("sonare/state")
    }

    /// Сложить в текст.
    /// Как хранится на диске.
    ///
    /// ⚠️ Только ЖЕЛАЕМОЕ. Ни содержимого, ни того, что подменяет наведение:
    /// одно живёт секунды, другое выводится из первых двух. Храни мы итог -
    /// после перезапуска человек получил бы чужие значения как свои.
    pub fn format(&self) -> String {
        let mut result = crate::protocol::format_snapshot(&crate::protocol::Snapshot {
            bypassed: self.bypassed,
            steered: self.steered,
            content: String::new(),
            values: self.list(),
            steers: Vec::new(),
            presets: Vec::new(),
        });
        result.truncate(result.len());
        result
    }

    /// Разобрать из текста. Незнакомые имена молча пропускаются.
    ///
    /// ⚠️ Молча - нарочно: сохранённое могло остаться от прежней раскладки
    /// ручек, и жаловаться на это при каждом запуске незачем.
    pub fn parse(text: &str) -> Self {
        let v = crate::protocol::parse_snapshot(text);
        let mut s = Self {
            bypassed: v.bypassed,
            steered: v.steered,
            ..Self::default()
        };
        for (name, value) in v.values {
            s.set(&name, value);
        }
        s
    }

    /// Приложить пресет. `false`, если ни одно имя не подошло.
    ///
    /// ⚠️ Меняет ЖЕЛАЕМОЕ - в этом и смысл: пресет это команда человека, а не
    /// наведение. Ползунки в окне переедут, и так и должно быть.
    pub fn apply_preset(&mut self, values: &[(String, f32)]) -> bool {
        let mut applied = false;
        for (name, value) in values {
            applied |= self.set(name, *value);
        }
        applied
    }

    /// Нынешние полосы выравнивания - то, что кладётся в свой пресет.
    ///
    /// ⚠️ Только полосы. Пресет выравнивания не должен переставлять
    /// виртуализацию и высоту: человек сохраняет тембр, а не всё подряд.
    pub fn bands(&self) -> Vec<(String, f32)> {
        self.list()
            .into_iter()
            .filter(|(name, _)| ports::BAND_NAMES.contains(&name.as_str()))
            .collect()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(katalog) = path.parent() {
            std::fs::create_dir_all(katalog)?;
        }
        std::fs::write(path, self.format())
    }

    /// Прочитать сохранённое. Нет файла - начальное состояние.
    pub fn read() -> Self {
        Self::read_from(&Self::path())
    }

    pub fn read_from(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }
}

/// Объявленные плагином пределы величины.
fn limits(name: &str) -> Option<(f32, f32)> {
    ports::descriptor()
        .ports
        .into_iter()
        .find(|p| p.name == name)
        .and_then(|p| p.limits)
}

#[cfg(test)]
#[path = "state.tests.rs"]
mod tests;
