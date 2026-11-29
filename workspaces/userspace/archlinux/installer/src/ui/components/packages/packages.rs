use crate::ui::l10n::Localizer;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};

use obscur_kit::{
    App, OkuiScreen, ScreenData, ScreenError, ScreenRow,
    identity::InternedSymbol,
    interaction::event::UiEvent,
    runtime::frame::FrameReason,
    view::view::{TEST_ID, View, ViewValue},
};

use super::{
    catalog::{APPLICATIONS, BASE, GRAPHICS},
    filter::Filter,
};

pub(crate) struct Packages {
    screen: OkuiScreen,
    data: ScreenData,
    l10n: Rc<Localizer>,
    selected: RefCell<BTreeSet<&'static str>>,
    filter: Cell<Filter>,
}

impl Packages {
    pub fn new(l10n: &Rc<Localizer>) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        data.set("base_packages", package_names(BASE));
        data.set(
            "graphics_packages",
            l10n.with_value("graphics", &package_names(GRAPHICS)),
        );
        let selected = RefCell::new(BTreeSet::new());
        publish(l10n, &data, &selected.borrow(), Filter::All);
        let screen = l10n.compile(include_str!("packages.okui"), data.clone())?;
        Ok(Self {
            screen,
            data,
            l10n: Rc::clone(l10n),
            selected,
            filter: Cell::new(Filter::All),
        })
    }

    pub fn refresh_language(&self) {
        self.data.set(
            "graphics_packages",
            self.l10n.with_value("graphics", &package_names(GRAPHICS)),
        );
        publish(
            &self.l10n,
            &self.data,
            &self.selected.borrow(),
            self.filter.get(),
        );
    }

    pub fn view(&self) -> View {
        self.screen.view()
    }

    pub fn selected(&self) -> Vec<&'static str> {
        self.selected.borrow().iter().copied().collect()
    }

    pub fn bind(self: &Rc<Self>, mut app: App) -> App {
        for (filter, id) in Filter::OPTIONS {
            let catalog = Rc::clone(self);
            app = app.on_command(InternedSymbol::named(&format!("catalog_{id}")), move || {
                catalog.filter.set(filter);
                publish(
                    &catalog.l10n,
                    &catalog.data,
                    &catalog.selected.borrow(),
                    filter,
                );
            });
        }
        let catalog = Rc::clone(self);
        let control = app.control();
        app.on_command(
            InternedSymbol::named("package_toggle"),
            move |event: &mut UiEvent| {
                let Some(target) = event.target() else {
                    return;
                };
                let catalog = Rc::clone(&catalog);
                control.with_runtime(move |runtime| {
                    let mut current = Some(target);
                    while let Some(node) = current.and_then(|id| runtime.tree().get(id)) {
                        let package = node.props().iter().find_map(|prop| {
                            if prop.name() == TEST_ID
                                && let ViewValue::Text(value) = prop.value()
                            {
                                return value.strip_prefix("package-");
                            }
                            None
                        });
                        if let Some(package) = package {
                            catalog.toggle(package);
                            runtime.request_frame(FrameReason::UiCommit);
                            return;
                        }
                        current = node.logical_parent().parent();
                    }
                });
            },
        )
    }

    fn toggle(&self, id: &str) {
        let Some(&(package, ..)) = APPLICATIONS.iter().find(|(package, ..)| *package == id) else {
            return;
        };
        let mut selected = self.selected.borrow_mut();
        if !selected.remove(package) {
            selected.insert(package);
        }
        publish(&self.l10n, &self.data, &selected, self.filter.get());
    }
}

fn publish(l10n: &Localizer, data: &ScreenData, selected: &BTreeSet<&str>, filter: Filter) {
    for (option, id) in Filter::OPTIONS {
        let active = option == filter;
        data.set(&format!("filter_{id}_active"), active);
        data.set(
            &format!("filter_{id}_class"),
            if active {
                "package-filter package-filter-active"
            } else {
                "package-filter"
            },
        );
        if active {
            data.set("catalog_filter", id);
        }
    }
    let rows: Vec<_> = APPLICATIONS
        .iter()
        .filter(|&&(id, _, _, group)| filter.matches(group, selected.contains(id)))
        .map(|&(id, title, description, _)| {
            let added = selected.contains(id);
            let class = if added {
                "package-option package-selected"
            } else {
                "package-option"
            };
            [
                ("id".into(), ViewValue::from(id)),
                ("title".into(), ViewValue::from(title)),
                (
                    "description".into(),
                    ViewValue::from(l10n.text(description)),
                ),
                (
                    "icon".into(),
                    ViewValue::from(format!("applications/{id}.png")),
                ),
                ("target".into(), ViewValue::from(format!("package-{id}"))),
                ("selected".into(), ViewValue::from(added)),
                ("class".into(), ViewValue::from(class)),
                (
                    "action".into(),
                    ViewValue::from(if added {
                        "lucide/circle-check.svg"
                    } else {
                        "lucide/circle-plus.svg"
                    }),
                ),
            ]
            .into_iter()
            .collect::<ScreenRow>()
        })
        .collect();
    data.set("catalog_empty", rows.is_empty());
    data.set_rows("applications", rows);
    data.set(
        "selection",
        l10n.with_value("apps-count", &selected.len().to_string()),
    );
}

fn package_names(list: &str) -> String {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join(" · ")
}
