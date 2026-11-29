use crate::ui::l10n::{Language, Localizer};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

use obscur_kit::{
    App, OkuiScreen, ScreenData, ScreenError, ScreenRow,
    identity::InternedSymbol,
    interaction::{event::UiEvent, pointer::PointerId},
    runtime::frame::FrameReason,
    view::view::{TEST_ID, View, ViewValue},
};

use super::{
    catalog::{self, DEFAULT_ZONE, REQUIRED_LOCALE},
    locale_names::LocaleNames,
    locale_selection::LocaleSelection,
    offset_slider, virtual_rows,
};

pub(crate) struct Regional {
    timezone_screen: OkuiScreen,
    locales_screen: OkuiScreen,
    data: ScreenData,
    l10n: Rc<Localizer>,
    zones: BTreeMap<i32, Vec<String>>,
    offsets: Vec<i32>,
    offset_position: Cell<f32>,
    city_offset_index: Cell<usize>,
    offset_drag: Cell<Option<PointerId>>,
    locale_names: RefCell<LocaleNames>,
    locales: Vec<String>,
    zone: RefCell<String>,
    zone_explicit: Cell<bool>,
    pub(super) selection: RefCell<LocaleSelection>,
    zone_filter: RefCell<String>,
    cities_reset: Cell<u64>,
    locale_filter: RefCell<String>,
    locales_reset: Cell<u64>,
}

impl Regional {
    pub fn new(l10n: &Rc<Localizer>) -> Result<Self, ScreenError> {
        let zones = catalog::time_zones(jiff::Timestamp::now());
        let offsets: Vec<_> = zones.keys().copied().collect();
        let utc = offsets.binary_search(&0).expect("UTC is always available");
        let initial_offset = suggested_offset(&zones, l10n.language()).unwrap_or(utc);
        let data = ScreenData::new();
        data.set("zone_query", "");
        data.set("zone_offset", catalog::utc_label(offsets[initial_offset]));
        data.set("zone_offset_position", initial_offset as f64);
        data.set("zone_offset_max", offsets.len().saturating_sub(1) as i64);
        data.set_rows("zone_offset_marks", offset_slider::marks(&offsets, utc));
        data.set("zone_offset_fixed", offsets.len() == 1);
        data.set("locale_query", "");
        data.set("zones_empty", false);
        data.set("locales_empty", false);
        data.set_rows("zones", Vec::new());
        data.set_rows("locales", Vec::new());
        data.set_rows("selected_locales", Vec::new());
        let timezone_screen = l10n.compile(include_str!("timezone.okui"), data.clone())?;
        let locales_screen = l10n.compile(include_str!("locales.okui"), data.clone())?;
        let regional = Self {
            timezone_screen,
            locales_screen,
            data,
            l10n: Rc::clone(l10n),
            zones,
            offsets,
            offset_position: Cell::new(initial_offset as f32),
            city_offset_index: Cell::new(initial_offset),
            offset_drag: Cell::new(None),
            locale_names: RefCell::new(LocaleNames::new(l10n.language())),
            locales: catalog::locales(),
            zone: RefCell::new(DEFAULT_ZONE.into()),
            zone_explicit: Cell::new(false),
            selection: RefCell::new(LocaleSelection::new(l10n.language().system_locale())),
            zone_filter: RefCell::default(),
            cities_reset: Cell::default(),
            locale_filter: RefCell::default(),
            locales_reset: Cell::default(),
        };
        regional.publish_zones();
        regional.publish_locales();
        Ok(regional)
    }

    pub fn timezone_view(&self) -> View {
        let view = offset_slider::paint(
            self.timezone_screen.view(),
            self.offset_position.get(),
            self.offsets.len().saturating_sub(1),
        );
        virtual_rows::configure(view, self.cities_reset.get(), self.locales_reset.get())
    }

    pub fn locales_view(&self) -> View {
        virtual_rows::configure(
            super::locale_drag::mark_rows(self.locales_screen.view()),
            0,
            self.locales_reset.get(),
        )
    }

    pub fn suggest_locale(&self, language: Language) {
        if !self.zone_explicit.get()
            && let Some(index) = suggested_offset(&self.zones, language)
        {
            self.set_offset(index as f32);
        }
        self.suggest_primary(language);
        self.locale_names.replace(LocaleNames::new(language));
        self.locales_reset.update(|value| value.wrapping_add(1));
        self.publish_locales();
        self.publish_zones();
    }

    pub fn summary(&self) -> (String, String, Vec<String>) {
        let selection = self.selection.borrow();
        let (primary, extra) = selection.ordered().split_first().expect("required locale");
        (self.zone.borrow().clone(), primary.clone(), extra.to_vec())
    }

    pub fn bind(self: &Rc<Self>, app: App) -> App {
        let zones = Rc::clone(self);
        let locales = Rc::clone(self);
        let slider = Rc::clone(self);
        let control = app.control();
        control.with_runtime(move |runtime| {
            runtime.on_value_input(
                InternedSymbol::named("regional_zone_offset"),
                move |low, _| {
                    slider.set_offset(low);
                },
            );
            runtime.on_text_input(InternedSymbol::named("regional_zone_search"), move |text| {
                zones.filter_cities(text);
            });
            runtime.on_text_input(
                InternedSymbol::named("regional_locale_search"),
                move |text| {
                    locales.filter_locales(text);
                },
            );
        });

        let drag_start = Rc::clone(self);
        let drag_end = Rc::clone(self);
        let capture = control.clone();
        let snap_frame = control.clone();
        let app = app
            .on_command(
                InternedSymbol::named("regional_offset_start"),
                move |event: &mut UiEvent| {
                    if let (Some(pointer), Some(target)) = (event.pointer(), event.target()) {
                        let pointer = pointer.pointer();
                        drag_start.offset_drag.set(Some(pointer));
                        capture.with_runtime(move |runtime| {
                            runtime.capture_pointer(pointer, target);
                        });
                    }
                },
            )
            .on_command(
                InternedSymbol::named("regional_offset_end"),
                move |event: &mut UiEvent| {
                    if let Some(pointer) = event.pointer()
                        && drag_end.end_offset_drag(pointer.pointer())
                    {
                        snap_frame.with_runtime(|runtime| {
                            runtime.request_frame(FrameReason::UiCommit);
                        });
                    }
                },
            );
        let regional = Rc::clone(self);
        super::locale_drag::bind(app, self).on_command(
            InternedSymbol::named("regional_select"),
            move |event: &mut UiEvent| {
                let mut current = event.target();
                let regional = Rc::clone(&regional);
                control.with_runtime(move |runtime| {
                    while let Some(node) = current.and_then(|id| runtime.tree().get(id)) {
                        let action = node.props().iter().find_map(|prop| {
                            if prop.name() == TEST_ID
                                && let ViewValue::Text(value) = prop.value()
                            {
                                return value.strip_prefix("regional-");
                            }
                            None
                        });
                        if let Some(action) = action {
                            regional.select(action);
                            runtime.request_frame(FrameReason::UiCommit);
                            return;
                        }
                        current = node.logical_parent().parent();
                    }
                });
            },
        )
    }

    fn select(&self, action: &str) {
        let Some((kind, id)) = action.split_once(':') else {
            return;
        };
        match kind {
            "zone" if self.cities().iter().any(|zone| zone == id) => {
                self.zone_explicit.set(true);
                self.zone.replace(id.into());
                self.suggest_primary(self.l10n.language());
                self.publish_zones();
                self.publish_locales();
            }
            "add" if self.locales.iter().any(|locale| locale == id) => {
                self.selection.borrow_mut().add(id);
                self.publish_locales();
            }
            "remove" => {
                self.selection.borrow_mut().remove(id);
                self.publish_locales();
            }
            _ => {}
        }
    }

    fn filter_cities(&self, text: &str) {
        self.zone_filter.replace(text.to_owned());
        self.cities_reset.update(|value| value.wrapping_add(1));
        self.publish_zones();
    }

    fn filter_locales(&self, text: &str) {
        self.locale_filter.replace(text.to_owned());
        self.locales_reset.update(|value| value.wrapping_add(1));
        self.publish_locales();
    }

    fn end_offset_drag(&self, pointer: PointerId) -> bool {
        if self.offset_drag.get() != Some(pointer) {
            return false;
        }
        self.offset_drag.set(None);
        self.set_offset(self.offset_position.get().round());
        true
    }

    fn set_offset(&self, position: f32) {
        if !position.is_finite() {
            return;
        }
        let previous = self.offset_index();
        let position = position.clamp(0.0, self.offsets.len().saturating_sub(1) as f32);
        self.offset_position.set(position);
        self.data.set("zone_offset_position", f64::from(position));
        if self.offset_index() != previous {
            self.data.set(
                "zone_offset",
                catalog::utc_label(self.offsets[self.offset_index()]),
            );
        }
        if self.offset_drag.get().is_none() {
            self.apply_offset();
        }
    }

    fn apply_offset(&self) {
        let index = self.offset_index();
        if self.city_offset_index.replace(index) != index {
            self.cities_reset.update(|value| value.wrapping_add(1));
            self.publish_zones();
        }
    }

    fn offset_index(&self) -> usize {
        self.offset_position.get().round() as usize
    }

    fn cities(&self) -> &[String] {
        &self.zones[&self.offsets[self.city_offset_index.get()]]
    }

    fn publish_zones(&self) {
        let zone = self.zone.borrow();
        let filter = self.zone_filter.borrow();
        let query = search_key(filter.trim());
        let index = self.offset_index();
        self.data.set("zone_query", filter.as_str());
        self.data
            .set("zone_offset", catalog::utc_label(self.offsets[index]));
        self.data.set("selected_zone", city_name(&zone));
        let rows = self
            .cities()
            .iter()
            .filter_map(|id| {
                let city = city_name(id);
                (matches(id, &query) || matches(&city, &query))
                    .then(|| choice_row(id, &city, "zone", id == &*zone))
            })
            .collect::<Vec<_>>();
        self.data.set("zones_empty", rows.is_empty());
        self.data.set_rows("zones", rows);
    }

    fn suggest_primary(&self, language: Language) {
        let locale = catalog::locale_for_zone(&self.zone.borrow(), &self.locales)
            .unwrap_or_else(|| language.system_locale());
        self.selection.borrow_mut().suggest(locale);
    }

    pub(super) fn publish_selected_locales(&self) {
        self.publish_drag_preview(None);
    }

    pub(super) fn publish_drag_preview(&self, preview: Option<(usize, usize, f32, f32)>) {
        let names = self.locale_names.borrow();
        let selection = self.selection.borrow();
        let rows = selection
            .ordered()
            .iter()
            .enumerate()
            .map(|(index, id)| {
                let label = names.label(id);
                let mut row = choice_row(id, &label, "remove", index == 0);
                let (class, style) = match preview {
                    Some((from, _, dy, _)) if from == index => (
                        "locale-selected-row locale-dragging",
                        format!("transform: translateY({dy:.2}px);"),
                    ),
                    Some((from, to, _, spacing)) => {
                        let shift = if from < index && index <= to {
                            -spacing
                        } else if to <= index && index < from {
                            spacing
                        } else {
                            0.0
                        };
                        let class = if to == index && from < to {
                            "locale-selected-row locale-drag-neighbor locale-drop-after"
                        } else if to == index && from > to {
                            "locale-selected-row locale-drag-neighbor locale-drop-before"
                        } else {
                            "locale-selected-row locale-drag-neighbor"
                        };
                        (class, format!("--locale-drag-shift: {shift:.2}px;"))
                    }
                    None => ("locale-selected-row", String::new()),
                };
                row.extend([
                    (
                        "row_class".into(),
                        ViewValue::from(if index == 0 {
                            format!("{class} locale-selected-primary")
                        } else {
                            class.into()
                        }),
                    ),
                    (
                        "grip_label".into(),
                        ViewValue::from(self.l10n.with_value("locale-grip", &label)),
                    ),
                    (
                        "action_label".into(),
                        ViewValue::from(self.l10n.with_value("locale-remove", &label)),
                    ),
                    ("row_style".into(), ViewValue::from(style)),
                    (
                        "sort_id".into(),
                        ViewValue::from(format!("locale-sort:{id}")),
                    ),
                    ("required".into(), ViewValue::from(id == REQUIRED_LOCALE)),
                ]);
                row
            })
            .collect::<Vec<_>>();
        self.data.set_rows("selected_locales", rows);
    }

    fn publish_locales(&self) {
        self.publish_selected_locales();
        let selection = self.selection.borrow();
        let filter = self.locale_filter.borrow();
        let query = search_key(filter.trim());
        self.data.set("locale_query", filter.as_str());
        let names = self.locale_names.borrow();
        let rows = self
            .locales
            .iter()
            .filter(|id| !selection.ordered().contains(id))
            .filter_map(|id| {
                let label = names.label(id);
                (matches(id, &query) || matches(&label, &query)).then(|| {
                    let mut row = choice_row(id, &label, "add", false);
                    row.insert(
                        "action_label".into(),
                        ViewValue::from(self.l10n.with_value("extra-add", &label)),
                    );
                    row
                })
            })
            .collect::<Vec<_>>();
        self.data.set("locales_empty", rows.is_empty());
        self.data.set_rows("locales", rows);
    }
}

fn suggested_offset(zones: &BTreeMap<i32, Vec<String>>, language: Language) -> Option<usize> {
    let reference_zone = match language {
        Language::Russian => "Europe/Moscow",
        Language::English => DEFAULT_ZONE,
    };
    zones
        .values()
        .position(|cities| cities.iter().any(|city| city == reference_zone))
}

fn matches(id: &str, query: &str) -> bool {
    query.is_empty() || search_key(id).contains(query)
}

fn search_key(text: &str) -> String {
    text.to_lowercase().replace('_', " ")
}

fn city_name(id: &str) -> String {
    let name = id.split_once('/').map_or(id, |(_, city)| city);
    name.replace('_', " ").replace('/', " · ")
}

fn choice_row(id: &str, label: &str, kind: &str, selected: bool) -> ScreenRow {
    [
        ("id".into(), ViewValue::from(id)),
        ("label".into(), ViewValue::from(label)),
        (
            "target".into(),
            ViewValue::from(format!("regional-{kind}:{id}")),
        ),
        ("selected".into(), ViewValue::from(selected)),
        (
            "class".into(),
            ViewValue::from(if selected {
                "regional-option regional-selected"
            } else {
                "regional-option"
            }),
        ),
    ]
    .into_iter()
    .collect()
}

#[cfg(test)]
#[path = "regional.tests.rs"]
mod tests;
