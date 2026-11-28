//! Пресеты выравнивания: именованные наборы значений ручек.
//!
//! ## ⚠️ Пресет — это КОМАНДА, а не наведение
//!
//! Разница существенная, и её стоит держать в голове:
//!
//! | | наведение (`steering`) | пресет |
//! |---|---|---|
//! | кто решает | служба, по тому что играет | человек |
//! | что меняет | подменяет значение по дороге в плагин | **желаемое состояние** |
//! | видно ли в окне | отдельной строкой «ведётся» | ползунки переезжают |
//!
//! То есть пресет — это то же самое, что подвигать двадцать ползунков руками,
//! только разом. Хозяин состояния при этом остаётся один: человек.
//!
//! ## Откуда берутся
//!
//! Два файла, второй поверх первого:
//!
//! ```text
//!     /etc/sonare/presets.conf          поставляемые
//!     ~/.config/sonare/presets.conf     свои
//! ```
//!
//! ⚠️ Свои — главный путь, а не запасной. Настоящие поправки по полосам зависят
//! от отдачи этих излучателей, а её никто не мерил. Пока микрофона нет,
//! измерительный прибор здесь — слушатель: подкрутил, сохранил, сравнил.
//!
//! Потому и есть `preset save`: он кладёт нынешние полосы в свой файл под именем.
//!
//! ## Строение файла
//!
//! ```text
//!     label.voice = Голос            подпись для окна
//!     voice.Полоса 2250 Гц = 3       значение ручки
//!     curve.rock = 60:8, 1000:-3     кривая контрольными точками
//! ```
//!
//! ⚠️ Кривая — главный способ переносить чужие пресеты. Канонические наборы
//! (Winamp и его потомки) заданы на ДЕСЯТИ полосах — 60, 170, 310, 600, 1000,
//! 3000, 6000, 12000, 14000, 16000 Гц, — и на нашу сетку из двадцати их не
//! переписать. Зато можно пересадить: точки задают ФОРМУ, а форма кладётся на
//! любую сетку.
//!
//! Между точками — прямая по логарифму частоты. За крайними точками — ровно.
//!
//! ⚠️ За краями именно РОВНО, а не продолжением наклона. Наша сетка идёт до
//! 19688 Гц, канонические пресеты кончаются на 16000; продолжи мы наклон, у
//! «Рока» на верхней полосе вышел бы подъём, которого никто не задумывал.
//!
//! ⚠️ Имена ручек сверяются с плагином: опечатка даёт жалобу, а не тихо принятую
//! строку, которая никогда ни к чему не приложится.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sonare_ports::ports;

/// Куда положены поставляемые пресеты.
pub const SHIPPED_PATH: &str = "/etc/sonare/presets.conf";

/// Переменная среды, подменяющая путь к поставляемым. Нужна испытаниям.
pub const PATH_ENV_VAR: &str = "SONARE_PRESETS";

/// Что вышло из чтения.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub accepted: usize,
    pub complaints: Vec<String>,
}

/// Один пресет.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preset {
    /// Как назвать человеку. Если подписи нет - показываем имя как есть.
    pub label: String,
    /// Что выставить: имя ручки -> значение.
    pub values: BTreeMap<String, f32>,
}

/// Все пресеты.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presets {
    presets: BTreeMap<String, Preset>,
}

impl Presets {
    /// Прочитать поставляемые и свои, вторые поверх первых.
    pub fn read() -> (Self, Report) {
        let shipped = match std::env::var_os(PATH_ENV_VAR) {
            Some(own) => PathBuf::from(own),
            None => PathBuf::from(SHIPPED_PATH),
        };

        let (mut presets, mut report) = Self::read_from(&shipped);

        // ⚠️ Свои читаем ВТОРЫМИ и накладываем поверх: человек должен иметь
        // возможность поправить поставляемый пресет, не трогая /etc.
        let (own, own_report) = Self::read_from(&Self::own_path());
        for (name, preset) in own.presets {
            presets.presets.insert(name, preset);
        }
        report.accepted += own_report.accepted;
        report.complaints.extend(own_report.complaints);

        (presets, report)
    }

    pub fn read_from(path: &Path) -> (Self, Report) {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => (Self::default(), Report::default()),
        }
    }

    /// Где лежат свои пресеты.
    pub fn own_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("sonare").join("presets.conf")
    }

    pub fn parse(text: &str) -> (Self, Report) {
        let mut presets = Self::default();
        let mut report = Report::default();

        for (number, line) in text.lines().enumerate() {
            let line = match line.split('#').next() {
                Some(without_comment) => without_comment.trim(),
                None => continue,
            };
            if line.is_empty() {
                continue;
            }

            let Some((key, value)) = line.split_once('=') else {
                report
                    .complaints
                    .push(format!("строка {}: нет знака равенства", number + 1));
                continue;
            };

            match presets.put(key.trim(), value.trim()) {
                Ok(()) => report.accepted += 1,
                Err(trouble) => report
                    .complaints
                    .push(format!("строка {}: {trouble}", number + 1)),
            }
        }

        (presets, report)
    }

    fn put(&mut self, key: &str, value: &str) -> Result<(), String> {
        if let Some(name) = key.strip_prefix("curve.") {
            let points = parse_curve(value)?;
            let entry = self.presets.entry(name.to_string()).or_default();
            for (band, gain) in on_our_grid(&points) {
                entry.values.insert(band, gain);
            }
            return Ok(());
        }
        if let Some(name) = key.strip_prefix("label.") {
            self.presets.entry(name.to_string()).or_default().label = value.to_string();
            return Ok(());
        }

        let Some((name, knob)) = key.split_once('.') else {
            return Err(format!("незнакомое имя «{key}»"));
        };
        let Some((from, to)) = limits(knob) else {
            return Err(format!("у плагина нет ручки «{knob}»"));
        };
        let Ok(number) = value.parse::<f32>() else {
            return Err(format!("«{value}» - не число"));
        };
        if !number.is_finite() {
            return Err("не число".to_string());
        }

        self.presets
            .entry(name.to_string())
            .or_default()
            .values
            .insert(knob.to_string(), number.clamp(from, to));
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    /// Имена и подписи - для окна и для перечня.
    pub fn list(&self) -> Vec<(String, String)> {
        self.presets
            .iter()
            .map(|(name, p)| {
                let label = if p.label.is_empty() {
                    name.clone()
                } else {
                    p.label.clone()
                };
                (name.clone(), label)
            })
            .collect()
    }

    /// Что выставляет пресет. Пусто, если такого нет.
    pub fn values(&self, name: &str) -> Vec<(String, f32)> {
        self.presets
            .get(name)
            .map(|p| p.values.iter().map(|(k, v)| (k.clone(), *v)).collect())
            .unwrap_or_default()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.presets.contains_key(name)
    }

    /// Сохранить набор значений своим пресетом, поверх прежнего с тем же именем.
    ///
    /// ⚠️ Пишет в СВОЙ файл, а не в поставляемый: `/etc` принадлежит установке,
    /// и правки туда затрёт первая же выкладка.
    pub fn save(name: &str, label: &str, values: &[(String, f32)]) -> std::io::Result<PathBuf> {
        let path = Self::own_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }

        // Читаем своё, подменяем один пресет, кладём обратно целиком.
        let (mut own, _) = Self::read_from(&path);
        let mut preset = Preset {
            label: label.to_string(),
            values: BTreeMap::new(),
        };
        for (knob, value) in values {
            preset.values.insert(knob.clone(), *value);
        }
        own.presets.insert(name.to_string(), preset);

        std::fs::write(&path, own.format())?;
        Ok(path)
    }

    /// Сложить обратно в текст файла.
    fn format(&self) -> String {
        let mut text = String::from(
            "# Пользовательские пресеты выравнивания.\n\
             #\n\
             # ⚠️ Накладываются поверх поставляемых из /etc/sonare/presets.conf:\n\
             # пресет с тем же именем можно переопределить, не трогая /etc.\n",
        );
        for (name, preset) in &self.presets {
            text.push('\n');
            if !preset.label.is_empty() {
                text.push_str(&format!("label.{name} = {}\n", preset.label));
            }
            for (knob, value) in &preset.values {
                text.push_str(&format!("{name}.{knob} = {value}\n"));
            }
        }
        text
    }
}

/// Контрольные точки кривой: `частота:усиление` через запятую.
fn parse_curve(text: &str) -> Result<Vec<(f32, f32)>, String> {
    let mut points = Vec::new();

    for piece in text.split(',') {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        let Some((frequency, gain)) = piece.split_once(':') else {
            return Err(format!("«{piece}» - не «частота:усиление»"));
        };
        let (Ok(frequency), Ok(gain)) =
            (frequency.trim().parse::<f32>(), gain.trim().parse::<f32>())
        else {
            return Err(format!("«{piece}» - не числа"));
        };
        if !frequency.is_finite() || !gain.is_finite() || frequency <= 0.0 {
            return Err(format!("«{piece}» - бессмысленная точка"));
        }
        points.push((frequency, gain));
    }

    if points.is_empty() {
        return Err("в кривой нет ни одной точки".to_string());
    }
    // ⚠️ Сортируем сами: человек вправе писать точки как ему удобно, а выборка
    // между ними требует порядка.
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(points)
}

/// Положить кривую на нашу сетку полос.
fn on_our_grid(points: &[(f32, f32)]) -> Vec<(String, f32)> {
    let limit = ports::BAND_LIMIT;
    ports::BAND_NAMES
        .iter()
        .zip(sonare_dsp::band::GRID.iter())
        .map(|(name, center)| {
            (
                (*name).to_string(),
                interpolate(points, *center).clamp(-limit, limit),
            )
        })
        .collect()
}

/// Значение кривой на частоте: прямая по логарифму, за краями - ровно.
fn interpolate(points: &[(f32, f32)], frequency: f32) -> f32 {
    let first = points[0];
    let last = points[points.len() - 1];
    if frequency <= first.0 {
        return first.1;
    }
    if frequency >= last.0 {
        return last.1;
    }

    for pair in points.windows(2) {
        let (fa, ga) = pair[0];
        let (fb, gb) = pair[1];
        if frequency >= fa && frequency <= fb {
            let span = fb.log10() - fa.log10();
            if span <= 0.0 {
                return gb;
            }
            let part = (frequency.log10() - fa.log10()) / span;
            return ga + (gb - ga) * part;
        }
    }
    last.1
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
#[path = "presets.tests.rs"]
mod tests;
