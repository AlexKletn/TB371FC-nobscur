use crate::ui::l10n::Localizer;
use std::{cell::Cell, rc::Rc};

use obscur_kit::{
    App, OkuiScreen, ScreenData, ScreenError, identity::InternedSymbol, view::view::View,
};

const MANAGERS: [(&str, &str); 4] = [
    ("gdm", "GDM"),
    ("sddm", "SDDM"),
    ("nwg_hello", "greetd + nwg-hello"),
    ("hyprlogin", "greetd + hyprlogin"),
];
const DESKTOPS: [(&str, &str); 5] = [
    ("gnome", "GNOME"),
    ("plasma", "KDE Plasma"),
    ("plasma_mobile", "Plasma Mobile"),
    ("phosh", "Phosh"),
    ("hyprland", "Hyprland"),
];

pub(crate) struct Environment {
    manager_screen: OkuiScreen,
    desktop_screen: OkuiScreen,
    data: ScreenData,
    manager: Cell<usize>,
    desktops: [Cell<bool>; DESKTOPS.len()],
}

impl Environment {
    pub fn new(l10n: &Localizer) -> Result<Self, ScreenError> {
        let data = ScreenData::new();
        let manager = Cell::new(0);
        let desktops = std::array::from_fn(|index| Cell::new(index == 0));
        publish_selection(&data, manager.get(), &desktops);
        let manager_screen = l10n.compile(include_str!("display_manager.okui"), data.clone())?;
        let desktop_screen = l10n.compile(include_str!("desktop.okui"), data.clone())?;
        Ok(Self {
            manager_screen,
            desktop_screen,
            data,
            manager,
            desktops,
        })
    }

    pub fn manager_view(&self) -> View {
        self.manager_screen.view()
    }

    pub fn desktop_view(&self) -> View {
        self.desktop_screen.view()
    }

    pub fn bind(self: &Rc<Self>, mut app: App) -> App {
        for (index, (id, _)) in MANAGERS.iter().enumerate() {
            let setup = Rc::clone(self);
            app = app.on_command(InternedSymbol::named(id), move || {
                setup.manager.set(index);
                setup.refresh();
            });
        }
        for (index, (id, _)) in DESKTOPS.iter().enumerate() {
            let setup = Rc::clone(self);
            app = app.on_command(InternedSymbol::named(id), move || {
                let selected = &setup.desktops[index];
                selected.set(!selected.get());
                setup.refresh();
            });
        }
        super::scroll_snap::bind(app)
    }

    pub fn is_complete(&self) -> bool {
        self.desktops.iter().any(Cell::get)
    }

    pub fn selected_manager(&self) -> &'static str {
        MANAGERS[self.manager.get()].0
    }

    pub fn selected_desktops(&self) -> impl Iterator<Item = &'static str> + '_ {
        DESKTOPS
            .iter()
            .zip(&self.desktops)
            .filter_map(|((id, _), selected)| selected.get().then_some(*id))
    }

    pub fn summary(&self) -> (String, String) {
        let manager = MANAGERS[self.manager.get()].1.to_owned();
        let desktops = DESKTOPS
            .iter()
            .zip(&self.desktops)
            .filter_map(|((_, label), selected)| selected.get().then_some(*label))
            .collect::<Vec<_>>()
            .join(", ");
        (manager, desktops)
    }

    fn refresh(&self) {
        publish_selection(&self.data, self.manager.get(), &self.desktops);
    }
}

fn publish_selection(data: &ScreenData, manager: usize, desktops: &[Cell<bool>]) {
    for (index, (id, _)) in MANAGERS.iter().enumerate() {
        publish_option(data, id, index == manager);
    }
    for ((id, _), selected) in DESKTOPS.iter().zip(desktops) {
        publish_option(data, id, selected.get());
    }
    data.set("incomplete", !desktops.iter().any(Cell::get));
}

fn publish_option(data: &ScreenData, id: &str, selected: bool) {
    data.set(&format!("{id}_selected"), selected);
    data.set(
        &format!("{id}_class"),
        if selected {
            "environment-option environment-selected"
        } else {
            "environment-option"
        },
    );
}
