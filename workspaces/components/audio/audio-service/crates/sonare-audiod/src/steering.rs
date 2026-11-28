//! Наведение обработки по содержимому.
//!
//! У стока это `mi-*` — пять выключателей: вести автоуровень, сведение к цели,
//! сжатие окружения, виртуализатор. Включены только в профиле `Dynamic`.
//! Разбор — `content.rs`.
//!
//! ## ⚠️ Главное: у состояния остаётся ОДИН хозяин
//!
//! Наведение меняет то, что уходит в плагин, но **не трогает желаемого**.
//! Человек поставил виртуализацию на 0,3 — она и останется 0,3, что бы ни играло;
//! наведение лишь подменяет значение по дороге.
//!
//! Иначе вышло бы ровно то, на чём мы уже обожглись (раздел 20.2 разбора): два
//! хозяина у одного состояния, и правки человека молча откатываются. Со стороны
//! это выглядит как «оно само сбрасывается» и ищется сутками.
//!
//! Потому же служба **докладывает наружу**, что она ведёт и на какие значения:
//! окно должно показать ползунок там, где его поставил человек, и рядом сказать,
//! что сейчас звучит иначе и почему.
//!
//! ## Настройка
//!
//! Живёт отдельно от `audio.conf`: тот читает **плагин** в звуковом процессе, а
//! этот — служба. Разные читатели, разное время жизни.
//!
//! ```text
//!     list.video = mpv, vlc
//!     video.Усиление речи = 0.8
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sonare_ports::ports;

use crate::content::{AppLists, Content};

/// Откуда читаем настройку наведения.
pub const DEFAULT_PATH: &str = "/etc/sonare/steering.conf";

/// Переменная среды, подменяющая путь. Нужна испытаниям.
pub const PATH_ENV_VAR: &str = "SONARE_STEERING_SETTINGS";

/// Что вышло из чтения настройки.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub accepted: usize,
    pub complaints: Vec<String>,
}

/// Настройка наведения.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steering {
    /// Списки приложений по видам содержимого.
    pub lists: AppLists,
    /// Что выставлять при каждом виде содержимого: имя ручки -> значение.
    profiles: BTreeMap<&'static str, BTreeMap<String, f32>>,
}

impl Steering {
    /// Прочитать настройку. Нет файла - наведение просто ничего не делает.
    pub fn read() -> (Self, Report) {
        let path = match std::env::var_os(PATH_ENV_VAR) {
            Some(own) => PathBuf::from(own),
            None => PathBuf::from(DEFAULT_PATH),
        };
        Self::read_from(&path)
    }

    pub fn read_from(path: &Path) -> (Self, Report) {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => (Self::default(), Report::default()),
        }
    }

    /// Разобрать настройку из текста.
    pub fn parse(text: &str) -> (Self, Report) {
        let mut steering = Self::default();
        let mut report = Report::default();

        for (id, line) in text.lines().enumerate() {
            let line = match line.split('#').next() {
                Some(without_comments) => without_comments.trim(),
                None => continue,
            };
            if line.is_empty() {
                continue;
            }

            let Some((key, value)) = line.split_once('=') else {
                report
                    .complaints
                    .push(format!("строка {}: нет знака равенства", id + 1));
                continue;
            };

            match steering.path(key.trim(), value.trim()) {
                Ok(()) => report.accepted += 1,
                Err(problem) => report
                    .complaints
                    .push(format!("строка {}: {problem}", id + 1)),
            }
        }

        (steering, report)
    }

    fn path(&mut self, key: &str, value: &str) -> Result<(), String> {
        if let Some(kind) = key.strip_prefix("list.") {
            let dest = match kind {
                "music" => &mut self.lists.music,
                "video" => &mut self.lists.video,
                "speech" => &mut self.lists.speech,
                _ => return Err(format!("неизвестный список «{kind}»")),
            };
            *dest = value
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            return Ok(());
        }

        let Some((kind, knob)) = key.split_once('.') else {
            return Err(format!("незнакомое имя «{key}»"));
        };
        let kind = match kind {
            "music" => Content::Music,
            "video" => Content::Video,
            "speech" => Content::Speech,
            _ => return Err(format!("неизвестный вид содержимого «{kind}»")),
        };

        // ⚠️ Имя ручки СВЕРЯЕТСЯ с плагином. Иначе опечатка дала бы строку,
        // которую служба честно прочла и никогда ни к чему не приложила, - а
        // человек слушал бы и гадал, почему наведение не работает.
        let Some((from, to)) = limits(knob) else {
            return Err(format!("у плагина нет ручки «{knob}»"));
        };
        let Ok(number) = value.parse::<f32>() else {
            return Err(format!("«{value}» - не число"));
        };
        if !number.is_finite() {
            return Err("не число".to_string());
        }

        self.profiles
            .entry(name_kind(kind))
            .or_default()
            .insert(knob.to_string(), number.clamp(from, to));
        Ok(())
    }

    /// Есть ли вообще чем наводить.
    pub fn empty(&self) -> bool {
        self.profiles.is_empty()
    }

    /// Что наведение выставляет при таком содержимом.
    ///
    /// ⚠️ Пусто, если содержимое неизвестно или это тишина: наводить наугад
    /// хуже, чем не наводить.
    pub fn corrections(&self, what: Content) -> Vec<(String, f32)> {
        if !what.can_steer() {
            return Vec::new();
        }
        self.profiles
            .get(name_kind(what))
            .map(|p| p.iter().map(|(i, z)| (i.clone(), *z)).collect())
            .unwrap_or_default()
    }
}

/// Имя вида, каким оно стоит в настройке.
fn name_kind(what: Content) -> &'static str {
    match what {
        Content::Music => "music",
        Content::Video => "video",
        Content::Speech => "speech",
        _ => "",
    }
}

/// Объявленные плагином пределы ручки.
fn limits(name: &str) -> Option<(f32, f32)> {
    if ports::DERIVED.contains(&name) {
        return None;
    }
    ports::descriptor()
        .ports
        .into_iter()
        .find(|p| p.name == name)
        .and_then(|p| p.limits)
}

#[cfg(test)]
#[path = "steering.tests.rs"]
mod tests;
