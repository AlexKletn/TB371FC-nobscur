//! Применение желаемого состояния к плагину.
//!
//! ⚠️ Это единственное место, которое разговаривает с PipeWire. Окно сюда не
//! ходит вовсе - оно знает только сокет службы.
//!
//! ⚠️ Через средства PipeWire (`pw-cli`, `pw-metadata`), а не через крейт
//! `pipewire`. Довод не в лени: крейт тянет свой цикл событий, а в окне уже есть
//! свой, и сводить два цикла ради десятка вызовов в секунду - работа
//! несоразмерная. Если понадобится частый обмен, это место и придётся переписать.
//!
//! ⚠️ Разбор вывода отделён от вызовов нарочно: так он проверяется без
//! работающего PipeWire, на образцах, снятых с натуры.

use std::collections::BTreeMap;

use crate::content::Stream;
use std::process::Command;

/// Имя узла обработки. Задаётся настройкой filter-chain.
use crate::audio_target::AudioTarget;

/// Приставка, которой плагин помечает свои ручки в списке свойств.
const PREFIX: &str = "spatial:";

/// Связь с обработкой.
pub struct Control {
    /// Номер узла. ⚠️ Меняется при каждом перезапуске PipeWire.
    pub node: u32,
}

impl Control {
    /// Найти обработку.
    pub(crate) fn find(target: &AudioTarget) -> Result<Self, String> {
        let output = run("pw-cli", &["ls", "Node"])?;
        let node_name = &target.pipewire_node;
        match parse_node_id(&output, node_name) {
            Some(node) => Ok(Self { node }),
            None => Err(format!(
                "узел «{node_name}» не найден - обработка не загружена?"
            )),
        }
    }

    /// Номер узла, с которым работаем. Для сообщений.
    pub fn id(&self) -> u32 {
        self.node
    }

    /// Прочитать все ручки.
    pub fn values(&self) -> Result<BTreeMap<String, f32>, String> {
        let output = run("pw-cli", &["e", &self.node.to_string(), "Props"])?;
        Ok(parse_values(&output))
    }

    /// Задать ручку.
    pub fn set(&self, name: &str, value: f32) -> Result<(), String> {
        let arg = format!("{{ params = [ \"{name}\" {value} ] }}");
        run("pw-cli", &["s", &self.node.to_string(), "Props", &arg]).map(|_| ())
    }

    /// Приложить всё желаемое состояние разом.
    ///
    /// ⚠️ Одним вызовом: плагин мог пересоздаться и потерять всё, и
    /// восстанавливать по одной ручке значило бы двадцать шесть подпроцессов.
    /// ⚠️ Принимает СПИСОК величин, а не состояние: то, что уходит в плагин, -
    /// это желаемое человеком, поверх которого могло лечь наведение по
    /// содержимому. Само желаемое при этом не меняется.
    pub(crate) fn apply(
        &self,
        target: &AudioTarget,
        values: &[(String, f32)],
        bypassed: bool,
    ) -> Result<(), String> {
        let mut all = values.to_vec();

        // ⚠️ Уровень прослушивания добавляем ЗДЕСЬ, а не держим в состоянии: он
        // производный, читается у железа и меняется всякий раз, когда трогают
        // громкость. Хранить его как желаемое значило бы завести второй
        // источник истины - ровно то, от чего мы уходили.
        if let Some(db) = level_db(target) {
            all.push(("Уровень прослушивания".to_string(), db));
        }

        self.set_many(&all)?;
        self.set_bypass(bypassed)
    }

    /// Задать сразу несколько ручек.
    ///
    /// ⚠️ Одним вызовом: каждый вызов - подпроцесс, и по одному на ручку это
    /// заметно подвешивало бы окно.
    pub fn set_many(&self, knobs: &[(String, f32)]) -> Result<(), String> {
        if knobs.is_empty() {
            return Ok(());
        }
        let mut arg = String::from("{ params = [");
        for (name, value) in knobs {
            arg.push_str(&format!(" \"{name}\" {value}"));
        }
        arg.push_str(" ] }");
        run("pw-cli", &["s", &self.node.to_string(), "Props", &arg]).map(|_| ())
    }

    /// Обходится ли обработка стороной.
    pub fn bypassed(&self) -> bool {
        run("pw-metadata", &["-n", "filters"])
            .map(|v| parse_bypass(&v, self.node))
            .unwrap_or(false)
    }

    /// Включить обработку или обойти её.
    ///
    /// ⚠️ Уже играющие потоки на месте не переставляются - так устроен
    /// WirePlumber. Слышно будет со следующего запуска воспроизведения.
    pub fn set_bypass(&self, bypassed: bool) -> Result<(), String> {
        run(
            "pw-metadata",
            &[
                "-n",
                "filters",
                &self.node.to_string(),
                "filter.smart.disabled",
                if bypassed { "true" } else { "false" },
            ],
        )
        .map(|_| ())
    }
}

/// Играющие сейчас потоки - для наведения по содержимому.
///
/// ⚠️ Два вызова, а не один: `pw-cli ls Node` отдаёт свойства, но НЕ отдаёт
/// состояния узла, а приостановленный проигрыватель висит в списке часами.
/// Состояние приходится спрашивать отдельно - зато только у тех узлов, что
/// оказались потоками, а их обычно ноль или один.
pub(crate) fn streams(target: &AudioTarget) -> Result<Vec<Stream>, String> {
    let output = run("pw-cli", &["ls", "Node"])?;
    let mut result = Vec::new();

    for (id, stream) in parse_streams(&output, &target.pipewire_node) {
        let Ok(svedeniya) = run("pw-cli", &["info", &id.to_string()]) else {
            continue;
        };
        result.push(Stream {
            playing: parse_playing(&svedeniya),
            ..stream
        });
    }

    Ok(result)
}

/// Аппаратная громкость в децибелах от полной шкалы.
///
/// ⚠️ Нужна равногромкости: поправка зависит от того, насколько тихо слушают, а
/// обработка сама этого знать не может. Читаем у карты - там источник истины.
fn level_db(target: &AudioTarget) -> Option<f32> {
    parse_level(
        &run(
            "amixer",
            &[
                "-c",
                target.alsa_card.as_deref()?,
                "sget",
                target.alsa_control.as_deref()?,
            ],
        )
        .ok()?,
    )
}

/// Децибелы из строки вида `Mono: Playback 157 [62%] [-49.00dB] [on]`.
pub fn parse_level(output: &str) -> Option<f32> {
    let line = parse_volume(output)?;
    // ⚠️ Ищем от «dB» НАЗАД, а не последнюю скобку: последняя - это «[on]».
    let end = line.find("dB")?;
    let start = line[..end].rfind('[')?;
    line[start + 1..end].trim().parse().ok()
}

fn run(what: &str, dovody: &[&str]) -> Result<String, String> {
    let result = Command::new(what)
        .args(dovody)
        // ⚠️ Числа от средств PipeWire и ALSA - в locale «C», с ТОЧКОЙ. Под
        // русской локалью `pw-cli` печатает «Float 0,000000», и разбор молча
        // отказывал: `parse::<f32>` запятой не понимает.
        //
        // ⚠️ Отказывал НЕ ВЕСЬ: «Поворот» отдаётся как `Int`, «Синтез низа» -
        // как `Bool`, и они разбирались. Оттого сверка каждые три секунды
        // объявляла расхождение по всем остальным ручкам и переписывала их
        // заново - сутками, и никто не замечал, потому что запись-то работала.
        //
        // Задаём среде ребёнка, а не полагаемся на среду службы: она приходит
        // от systemd и может смениться без нашего ведома.
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("не запустить {what}: {e}"))?;

    if !result.status.success() {
        return Err(format!(
            "{what} отказал: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

/* ── разбор: без системы, проверяется на образцах ─────────────────────────── */

/// Номер узла по имени, из вывода `pw-cli ls Node`.
///
/// Строение вывода: строка `id N, type …`, а следом свойства узла с отступом.
/// Значит запоминаем последний увиденный номер и отдаём его, когда встретим
/// нужное имя.
pub fn parse_node_id(output: &str, name: &str) -> Option<u32> {
    let needle = format!("node.name = \"{name}\"");
    let mut last = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(tail) = trimmed.strip_prefix("id ") {
            last = tail
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|c| c.parse::<u32>().ok());
        } else if trimmed.contains(&needle) {
            return last;
        }
    }

    None
}

/// Потоки воспроизведения из вывода `pw-cli ls Node`.
///
/// Строение вывода: строка `id N, type …`, следом свойства узла с отступом.
///
/// ⚠️ СВОИ узлы отбрасываем. У `sonare_output` класс тоже
/// `Stream/Output/Audio` - без этого наведение видело бы поток всегда, даже в
/// полной тишине, и вечно считало бы, что что-то играет.
pub fn parse_streams(output: &str, filter_node: &str) -> Vec<(u32, Stream)> {
    let mut result = Vec::new();
    let mut id: Option<u32> = None;
    let mut props: BTreeMap<String, String> = BTreeMap::new();

    for line in output.lines() {
        let s = line.trim();
        if let Some(tail) = s.strip_prefix("id ") {
            if let Some(n) = id.take()
                && let Some(p) = build_stream(&props, filter_node)
            {
                result.push((n, p));
            }
            props.clear();
            id = tail
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|c| c.parse::<u32>().ok());
        } else if let Some((key, value)) = s.split_once(" = ") {
            props.insert(
                key.trim().to_string(),
                value.trim().trim_matches('"').to_string(),
            );
        }
    }
    if let Some(n) = id
        && let Some(p) = build_stream(&props, filter_node)
    {
        result.push((n, p));
    }

    result
}

/// Собрать поток из свойств узла. `None`, если это не поток или это мы сами.
fn build_stream(props: &BTreeMap<String, String>, filter_node: &str) -> Option<Stream> {
    if props.get("media.class").map(String::as_str) != Some("Stream/Output/Audio") {
        return None;
    }

    let name = props
        .get("application.name")
        .or_else(|| props.get("node.name"))
        .cloned()
        .unwrap_or_default();

    // ⚠️ Свой выход - не чужой поток.
    if props
        .get("node.name")
        .is_some_and(|name| name.starts_with(filter_node))
    {
        return None;
    }

    Some(Stream {
        role: props.get("media.role").cloned().unwrap_or_default(),
        application: name,
        // Состояние в этом выводе не приходит - спросим отдельно.
        playing: false,
    })
}

/// Играет ли узел, из вывода `pw-cli info N`.
///
/// ⚠️ Ищем «state:» ВНУТРИ строки, а не в её начале. `pw-cli` помечает
/// изменившиеся поля звёздочкой, и строка приходит как `*\tstate: "running"` -
/// проверка начала строки не срабатывала никогда, и наведение вечно считало,
/// что играет тишина. Звёздочка была видна в моём же замере, и я её проглядел.
pub fn parse_playing(output: &str) -> bool {
    output
        .lines()
        .any(|s| s.contains("state:") && s.contains("running"))
}

/// Значения ручек из вывода `pw-cli e … Props`.
///
/// Строение: строка `String "spatial:ИМЯ"`, следом строка со значением -
/// `Float`, `Bool` или `Int`.
pub fn parse_values(output: &str) -> BTreeMap<String, f32> {
    let mut result = BTreeMap::new();
    let mut awaiting: Option<String> = None;

    for line in output.lines() {
        let s = line.trim();

        if let Some(name) = name_knobs(s) {
            awaiting = Some(name);
            continue;
        }

        let Some(name) = awaiting.take() else {
            continue;
        };

        if let Some(z) = number_from(s) {
            result.insert(name, z);
        }
    }

    result
}

/// Число из строки со значением: `Float`, `Int` или `Bool`.
///
/// ⚠️ Выключатель отдаём числом: в окне он тот же ползунок, только с двумя
/// положениями, и разнотипность здесь была бы лишней.
fn number_from(line: &str) -> Option<f32> {
    if let Some(h) = line.strip_prefix("Float ") {
        // ⚠️ Запятую всё же принимаем: locale «C» мы задаём сами, но образец
        // мог быть снят руками из-под другой локали, и падать на этом незачем.
        h.trim().replace(',', ".").parse::<f32>().ok()
    } else if let Some(h) = line.strip_prefix("Int ") {
        h.trim().parse::<i32>().ok().map(|c| c as f32)
    } else {
        line.strip_prefix("Bool ")
            .map(|h| f32::from(h.trim() == "true"))
    }
}

/// Имя ручки из строки вида `String "spatial:Высота"`.
fn name_knobs(line: &str) -> Option<String> {
    let tail = line.strip_prefix("String \"")?;
    let vnutri = tail.strip_suffix('"')?;
    vnutri.strip_prefix(PREFIX).map(|i| i.to_string())
}

/// Обходится ли узел, из вывода `pw-metadata -n filters`.
pub fn parse_bypass(output: &str, node: u32) -> bool {
    let nash = format!("id:{node} ");
    output
        .lines()
        .any(|s| s.contains(&nash) && s.contains("filter.smart.disabled") && s.contains("'true'"))
}

/// Громкость словами из вывода `amixer sget`.
pub fn parse_volume(output: &str) -> Option<String> {
    output
        .lines()
        .rev()
        .find(|s| s.contains("Playback") && s.contains("dB"))
        .map(|s| s.trim().to_string())
}

#[cfg(test)]
#[path = "apply.tests.rs"]
mod tests;
