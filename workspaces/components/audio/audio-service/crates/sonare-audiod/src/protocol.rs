//! Договор между службой и её собеседниками.
//!
//! ⚠️ Разделение по образцу «команда отдельно, запрос отдельно»:
//!
//!   * собеседник **только просит** - выставить величину, обойти обработку;
//!   * состояние он **не хранит и не выдумывает**, а рисует то, что прислали.
//!
//! Ради этого всё и затевалось. Прежде окно держало свою копию значений и
//! опрашивало PipeWire раз в две секунды, заменяя её прочитанным. Любое
//! расхождение между копией и настоящим состоянием выглядело как «выставленное
//! сбрасывается в ноль», и разобрать, кто прав, было нечем.
//!
//! ⚠️ Договор **построчный и текстовый** нарочно. Не из простоты: его можно
//! посмотреть и подёргать руками -
//!
//! ```text
//!     socat - UNIX-CONNECT:/run/user/1000/sonare.sock
//! ```
//!
//! а двоичный пришлось бы отлаживать особым средством, которого нет.

use std::fmt;

/// Что просит собеседник.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Выставить величину: `set ИМЯ ЗНАЧЕНИЕ`.
    Set { name: String, value: f32 },
    /// Обойти обработку или вернуть: `bypass on|off`.
    Bypass(bool),
    /// Вести обработку по содержимому или нет: `steering on|off`.
    Steering(bool),
    /// Всё в ноль: `reset`.
    Reset,
    /// Прислать состояние сейчас: `state`.
    State,
    /// Взять пресет выравнивания: `preset ИМЯ`.
    ///
    /// ⚠️ В отличие от наведения, это КОМАНДА ЧЕЛОВЕКА: она меняет желаемое
    /// состояние, как если бы ползунки подвигали руками.
    Preset(String),
    /// Сохранить нынешние полосы своим пресетом: `preset-save ИМЯ ПОДПИСЬ`.
    SavePreset { name: String, label: String },
}

/// Чего не понял разборщик.
#[derive(Clone, Debug, PartialEq)]
pub enum ParseError {
    Pusto,
    NeznakomayaProsba(String),
    NoValue,
    NotANumber(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Pusto => write!(f, "пустая строка"),
            ParseError::NeznakomayaProsba(s) => write!(f, "незнакомая просьба «{s}»"),
            ParseError::NoValue => write!(f, "не хватает величины"),
            ParseError::NotANumber(s) => write!(f, "«{s}» - не число"),
        }
    }
}

impl Request {
    /// Разобрать строку от собеседника.
    ///
    /// ⚠️ Имя величины может содержать пробелы («Полоса 47 Гц»), поэтому число
    /// отделяется С КОНЦА, а не первым разрывом. Разбор слева направо ломался бы
    /// на каждой полосе.
    pub fn parse(line: &str) -> Result<Request, ParseError> {
        let line = line.trim();
        if line.is_empty() {
            return Err(ParseError::Pusto);
        }

        let (slovo, tail) = match line.split_once(char::is_whitespace) {
            Some((s, h)) => (s, h.trim()),
            None => (line, ""),
        };

        match slovo {
            "state" => Ok(Request::State),
            "reset" => Ok(Request::Reset),
            "bypass" => match tail {
                "on" => Ok(Request::Bypass(true)),
                "off" => Ok(Request::Bypass(false)),
                "" => Err(ParseError::NoValue),
                other => Err(ParseError::NotANumber(other.to_string())),
            },
            "steering" => match tail {
                "on" => Ok(Request::Steering(true)),
                "off" => Ok(Request::Steering(false)),
                "" => Err(ParseError::NoValue),
                other => Err(ParseError::NotANumber(other.to_string())),
            },
            "preset" => {
                if tail.is_empty() {
                    return Err(ParseError::NoValue);
                }
                Ok(Request::Preset(tail.to_string()))
            }
            "preset-save" => {
                let (name, label) = match tail.split_once(char::is_whitespace) {
                    Some((n, l)) => (n.trim(), l.trim()),
                    None => (tail, ""),
                };
                if name.is_empty() {
                    return Err(ParseError::NoValue);
                }
                Ok(Request::SavePreset {
                    name: name.to_string(),
                    label: label.to_string(),
                })
            }
            "set" => {
                let (name, number) = tail
                    .rsplit_once(char::is_whitespace)
                    .ok_or(ParseError::NoValue)?;
                let name = name.trim();
                if name.is_empty() {
                    return Err(ParseError::NoValue);
                }
                let value: f32 = number
                    .trim()
                    .parse()
                    .map_err(|_| ParseError::NotANumber(number.trim().to_string()))?;
                if !value.is_finite() {
                    return Err(ParseError::NotANumber(number.trim().to_string()));
                }
                Ok(Request::Set {
                    name: name.to_string(),
                    value,
                })
            }
            other => Err(ParseError::NeznakomayaProsba(other.to_string())),
        }
    }
}

/// Сложить строку просьбы - для собеседника.
impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Request::Set { name, value } => write!(f, "set {name} {value}"),
            Request::Bypass(yes) => write!(f, "bypass {}", if *yes { "on" } else { "off" }),
            Request::Steering(yes) => write!(f, "steering {}", if *yes { "on" } else { "off" }),
            Request::Reset => write!(f, "reset"),
            Request::State => write!(f, "state"),
            Request::Preset(name) => write!(f, "preset {name}"),
            Request::SavePreset { name, label } => write!(f, "preset-save {name} {label}"),
        }
    }
}

/// Строка, которой служба заканчивает выдачу состояния.
pub const END: &str = ".";

/// Всё, что служба рассказывает о себе.
///
/// ⚠️ Величины и наведение отдаются ОТДЕЛЬНО, а не сведёнными в одно. Окно
/// должно показать ползунок там, где его поставил человек, и рядом сказать, что
/// сейчас звучит иначе и почему. Отдай мы только итог - человек видел бы
/// движущиеся сами по себе ползунки, то есть ровно ту беду, от которой мы
/// уходили, заводя единственного хозяина состояния.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub bypassed: bool,
    /// Включено ли наведение по содержимому.
    pub steered: bool,
    /// Что сейчас играет, словом. Пусто, если служба не знает.
    pub content: String,
    /// Желаемое человеком.
    pub values: Vec<(String, f32)>,
    /// Что из этого сейчас подменяет наведение.
    pub steers: Vec<(String, f32)>,
    /// Какие пресеты есть: имя и подпись.
    pub presets: Vec<(String, String)>,
}

/// Сложить полную выдачу - для связи.
pub fn format_snapshot(v: &Snapshot) -> String {
    let mut result = String::new();
    result.push_str(&format!(
        "bypass {}\n",
        if v.bypassed { "on" } else { "off" }
    ));
    result.push_str(&format!(
        "steering {}\n",
        if v.steered { "on" } else { "off" }
    ));
    if !v.content.is_empty() {
        result.push_str(&format!("content {}\n", v.content));
    }
    for (name, value) in &v.values {
        result.push_str(&format!("{name} = {value}\n"));
    }
    for (name, value) in &v.steers {
        result.push_str(&format!("steers {name} = {value}\n"));
    }
    for (name, label) in &v.presets {
        result.push_str(&format!("preset {name} {label}\n"));
    }
    result.push_str(END);
    result.push('\n');
    result
}

/// Разобрать полную выдачу.
pub fn parse_snapshot(snapshot: &str) -> Snapshot {
    let mut v = Snapshot::default();

    for line in snapshot.lines() {
        let s = line.trim();
        if s == END {
            break;
        }
        if let Some(tail) = s.strip_prefix("bypass ") {
            v.bypassed = tail.trim() == "on";
            continue;
        }
        if let Some(tail) = s.strip_prefix("steering ") {
            v.steered = tail.trim() == "on";
            continue;
        }
        if let Some(tail) = s.strip_prefix("content ") {
            v.content = tail.trim().to_string();
            continue;
        }
        if let Some(tail) = s.strip_prefix("preset ") {
            let (name, label) = match tail.trim().split_once(char::is_whitespace) {
                Some((n, l)) => (n.trim().to_string(), l.trim().to_string()),
                None => (tail.trim().to_string(), tail.trim().to_string()),
            };
            v.presets.push((name, label));
            continue;
        }
        // ⚠️ «steers» разбираем ДО общего случая: иначе имя ручки уехало бы в
        // величины как «steers Высота», и окно правило бы несуществующее.
        let (dest, s) = match s.strip_prefix("steers ") {
            Some(tail) => (&mut v.steers, tail.trim()),
            None => (&mut v.values, s),
        };
        if let Some((name, number)) = s.rsplit_once('=')
            && let Ok(z) = number.trim().parse::<f32>()
        {
            dest.push((name.trim().to_string(), z));
        }
    }

    v
}

/// Сложить выдачу состояния.
///
/// ⚠️ Заканчивается строкой из одной точки: собеседнику надо знать, что выдача
/// кончилась, а не ждать вечно.
pub fn format_state(bypassed: bool, values: &[(String, f32)]) -> String {
    let mut result = String::new();
    result.push_str(&format!("bypass {}\n", if bypassed { "on" } else { "off" }));
    for (name, value) in values {
        result.push_str(&format!("{name} = {value}\n"));
    }
    result.push_str(END);
    result.push('\n');
    result
}

/// Разобрать выдачу состояния.
pub fn parse_state(snapshot: &str) -> (bool, Vec<(String, f32)>) {
    let mut bypassed = false;
    let mut values = Vec::new();

    for line in snapshot.lines() {
        let s = line.trim();
        if s == END {
            break;
        }
        if let Some(tail) = s.strip_prefix("bypass ") {
            bypassed = tail.trim() == "on";
            continue;
        }
        if let Some((name, number)) = s.rsplit_once('=')
            && let Ok(z) = number.trim().parse::<f32>()
        {
            values.push((name.trim().to_string(), z));
        }
    }

    (bypassed, values)
}

#[cfg(test)]
#[path = "protocol.tests.rs"]
mod tests;
