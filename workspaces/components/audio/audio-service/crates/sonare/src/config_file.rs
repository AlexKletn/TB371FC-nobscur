//! Настройка из файла: всё, что меряется, а не крутится на слух.
//!
//! ⚠️ Разделение важное, и путать его не надо:
//!
//! | | где живёт | как меняется |
//! |---|---|---|
//! | **ручки** - что подбирают слушая | управляющие входы плагина | на ходу |
//! | **размещение** - что меряют линейкой | этот файл | раз и надолго |
//!
//! Заводить ручку для того, что померено, - значит завести **второй источник
//! истины**. Мы на таком уже теряли вечер (разбор - `implementation/04`,
//! разделы 10-12), и повторять не станем.
//!
//! ## Облик
//!
//! ```text
//!     # решётка - примечание до конца строки
//!     geometry.horizontal_mm = 280
//! ```
//!
//! ⚠️ Свой разбор, а не готовый разборщик. Не из упрямства: годных величин здесь
//! десяток, все числовые, а любой распространённый разборщик настроек тянет за
//! собой `serde` со всем деревом зависимостей - **внутрь плагина, работающего в
//! потоке реального времени**. Полсотни строк своего дешевле.
//!
//! ⚠️ Отсутствие файла - НЕ беда: тогда действуют значения по умолчанию. А вот
//! непонятная строка в нём - беда, и о ней надо сказать: молча взять умолчание
//! там, где человек что-то написал, хуже, чем пожаловаться.

use std::path::{Path, PathBuf};

use sonare_dsp::Settings;
use sonare_dsp::band::GRID;

/// Где искать настройку, если не сказано иное.
pub const DEFAULT_PATH: &str = "/etc/sonare/audio.conf";

/// Переменная среды, подменяющая путь. Нужна испытаниям и пробам.
pub const PATH_ENV_VAR: &str = "SONARE_AUDIO_SETTINGS";

/// Что вышло из чтения.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    /// Сколько величин применено.
    pub accepted: usize,
    /// Строки, которых разборщик не понял.
    pub complaints: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.complaints.is_empty()
    }
}

/// Прочитать настройку с диска и приложить к `settings`.
///
/// Возвращает путь, откуда читали (если файл нашёлся), и отчёт.
pub fn read(settings: &mut Settings) -> (Option<PathBuf>, Report) {
    let path = match std::env::var_os(PATH_ENV_VAR) {
        Some(own) => PathBuf::from(own),
        None => PathBuf::from(DEFAULT_PATH),
    };

    read_from(settings, &path)
}

/// То же, но из заданного пути.
pub fn read_from(settings: &mut Settings, path: &Path) -> (Option<PathBuf>, Report) {
    match std::fs::read_to_string(path) {
        Ok(text) => (Some(path.to_path_buf()), apply(settings, &text)),
        // ⚠️ Нет файла - не беда: значит действуют умолчания.
        Err(_) => (None, Report::default()),
    }
}

/// Разобрать текст настройки и приложить к `settings`.
///
/// ⚠️ Отделено от чтения с диска нарочно: разбор так проверяется без файлов.
pub fn apply(settings: &mut Settings, text: &str) -> Report {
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

        let key = key.trim();
        let Ok(number) = value.trim().parse::<f32>() else {
            report
                .complaints
                .push(format!("строка {}: «{}» - не число", id + 1, value.trim()));
            continue;
        };

        if !number.is_finite() {
            report
                .complaints
                .push(format!("строка {}: не число", id + 1));
            continue;
        }

        if path(settings, key, number) {
            report.accepted += 1;
        } else {
            report
                .complaints
                .push(format!("строка {}: незнакомое имя «{key}»", id + 1));
        }
    }

    report
}

/// Положить величину по имени. `false`, если имя незнакомо.
fn path(n: &mut Settings, key: &str, number: f32) -> bool {
    match key {
        // Размещение: то, что меряется линейкой.
        "geometry.horizontal_mm" => n.geometry.horizontal_mm = number,
        "geometry.vertical_mm" => n.geometry.vertical_mm = number,
        "geometry.distance_mm" => n.geometry.distance_mm = number,
        "geometry.head_radius_mm" => n.geometry.head_radius_mm = number,

        // Синтез низа: границы полос - свойства самих излучателей.
        "bass_synth.source_low_hz" => n.bass_synth.base_bass = number,
        "bass_synth.source_high_hz" => n.bass_synth.base_treble = number,
        "bass_synth.blend_low_hz" => n.bass_synth.blend_bass = number,
        "bass_synth.blend_high_hz" => n.bass_synth.blend_treble = number,
        "bass_synth.cutoff_below_hz" => n.bass_synth.cutoff_do = number,
        "bass_synth.harmonic_2_db" => n.bass_synth.harmonics_db[0] = number,
        "bass_synth.harmonic_3_db" => n.bass_synth.harmonics_db[1] = number,
        "bass_synth.harmonic_4_db" => n.bass_synth.harmonics_db[2] = number,

        // Виртуализация: в какой полосе подавлять перекрёстные пути.
        "virtualizer.low_hz" => n.virtualizer.bass = number,
        "virtualizer.high_hz" => n.virtualizer.treble = number,

        // Высота.
        "height.boost_db" => n.height.boost_db = number,
        "height.diffuse" => n.height.diffuse = number,

        // Подъём низа: где поднимать и сколько позволено.
        "bass_boost.frequency_hz" => n.bass_boost.frequency = number,
        "bass_boost.width_octaves" => n.bass_boost.width_octaves = number,
        "bass_boost.limit_db" => n.bass_boost.limit_db = number,
        "bass_boost.headroom_db" => n.bass_boost.headroom_db = number,

        // Разнос низа: где кончается всенаправленное излучение корпуса.
        "shuffler.corner_hz" => n.shuffler.corner_hz = number,
        "shuffler.boost_db" => n.shuffler.boost_db = number,

        // Усиление речи: где она живёт и где поднимать. Свойства слуха и речи,
        // а не вкус.
        "speech.low_hz" => n.speech.bass = number,
        "speech.high_hz" => n.speech.treble = number,
        "speech.center_hz" => n.speech.center = number,
        "speech.q" => n.speech.q = number,
        "speech.boost_db" => n.speech.boost_db = number,

        // Сведение к цели: насколько сильно позволено править одну полосу.
        "ieq.limit_db" => n.ieq.limit_db = number,

        // Целевая кривая: `ieq.target_1031_hz_db`, по одному имени на полосу.
        //
        // ⚠️ Разбирается по образцу, а не двадцатью строками в этом переборе:
        // так частота в имени СВЕРЯЕТСЯ с сеткой, и опечатка в ней даёт жалобу,
        // а не тихо принятую строку, которая ничего не делает.
        _ => return path_target(n, key, number),
    }
    true
}

/// Положить полосу целевой кривой. `false`, если имя не подходит под образец
/// или названа частота, которой в сетке нет.
fn path_target(n: &mut Settings, key: &str, number: f32) -> bool {
    let Some(tail) = key.strip_prefix("ieq.target_") else {
        return false;
    };
    let Some(frequency) = tail.strip_suffix("_hz_db") else {
        return false;
    };
    let Ok(frequency) = frequency.parse::<u32>() else {
        return false;
    };
    let Some(id) = GRID.iter().position(|c| *c as u32 == frequency) else {
        return false;
    };
    n.ieq.target_db[id] = number;
    true
}

#[cfg(test)]
#[path = "config_file.tests.rs"]
mod tests;
