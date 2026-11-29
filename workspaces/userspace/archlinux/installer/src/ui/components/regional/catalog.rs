use std::collections::{BTreeMap, BTreeSet};

use icu_locale::LocaleExpander;
use icu_locale_core::LanguageIdentifier;

const ZONE_TABLE: &str = "/usr/share/zoneinfo/zone.tab";

pub(super) const DEFAULT_ZONE: &str = "Etc/UTC";
pub(super) const REQUIRED_LOCALE: &str = "en_US.UTF-8";

pub(super) fn time_zones(now: jiff::Timestamp) -> BTreeMap<i32, Vec<String>> {
    let table = std::fs::read_to_string(ZONE_TABLE).unwrap_or_default();
    let zones = with_shortcuts(
        &[
            DEFAULT_ZONE,
            "Europe/Moscow",
            "Europe/Berlin",
            "Asia/Yekaterinburg",
        ],
        zone_entries(&table).map(|(_, zone)| zone),
    );
    let mut offsets = BTreeMap::<_, Vec<_>>::new();
    for zone in zones {
        if let Ok(time_zone) = jiff::tz::TimeZone::get(&zone) {
            let offset = time_zone.to_offset(now).seconds();
            offsets.entry(offset).or_default().push(zone);
        }
    }
    let utc = offsets.entry(0).or_default();
    if !utc.iter().any(|zone| zone == DEFAULT_ZONE) {
        utc.insert(0, DEFAULT_ZONE.into());
    }
    offsets
}

pub(super) fn utc_label(offset: i32) -> String {
    if offset == 0 {
        return "UTC".into();
    }
    let sign = if offset < 0 { '−' } else { '+' };
    let seconds = offset.unsigned_abs();
    format!("UTC{sign}{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
}

pub(super) fn locale_for_zone<'a>(zone: &str, supported: &'a [String]) -> Option<&'a str> {
    let table = std::fs::read_to_string(ZONE_TABLE).ok()?;
    let (country, _) = zone_entries(&table).find(|(_, id)| *id == zone)?;
    let mut locale = format!("und-{country}")
        .parse::<LanguageIdentifier>()
        .ok()?;
    LocaleExpander::new_extended().maximize(&mut locale);
    let base = format!("{}_{country}", locale.language);
    let utf8 = format!("{base}.UTF-8");
    supported
        .iter()
        .find(|id| **id == utf8)
        .or_else(|| supported.iter().find(|id| **id == base))
        .map(String::as_str)
}

fn zone_entries(table: &str) -> impl Iterator<Item = (&str, &str)> {
    table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let country = fields.next()?;
            let zone = fields.nth(1)?;
            Some((country, zone))
        })
}

pub(super) fn locales() -> Vec<String> {
    let manifest = std::fs::read_to_string("/etc/locale.gen")
        .or_else(|_| std::fs::read_to_string("/usr/share/i18n/SUPPORTED"))
        .unwrap_or_default();
    with_shortcuts(
        &[REQUIRED_LOCALE, "ru_RU.UTF-8", "en_GB.UTF-8", "de_DE.UTF-8"],
        manifest.lines().filter_map(|line| {
            let mut fields = line.trim_start_matches('#').split_whitespace();
            let name = fields.next()?;
            (fields.next() == Some("UTF-8") && fields.next().is_none()).then_some(name)
        }),
    )
}

fn with_shortcuts<'a>(
    shortcuts: &[&'a str],
    entries: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut rest: BTreeSet<_> = entries.collect();
    for shortcut in shortcuts {
        rest.remove(shortcut);
    }
    shortcuts
        .iter()
        .copied()
        .chain(rest)
        .map(str::to_owned)
        .collect()
}
