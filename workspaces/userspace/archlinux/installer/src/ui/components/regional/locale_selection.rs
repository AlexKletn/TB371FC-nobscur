use super::catalog::REQUIRED_LOCALE;

pub(super) struct LocaleSelection {
    ordered: Vec<String>,
    manual_order: bool,
}

impl LocaleSelection {
    pub(super) fn new(primary: &str) -> Self {
        let mut ordered = vec![primary.into()];
        if primary != REQUIRED_LOCALE {
            ordered.push(REQUIRED_LOCALE.into());
        }
        Self {
            ordered,
            manual_order: false,
        }
    }

    pub(super) fn ordered(&self) -> &[String] {
        &self.ordered
    }

    pub(super) fn suggest(&mut self, locale: &str) {
        if self.manual_order || self.ordered[0] == locale {
            return;
        }
        if self.ordered[0] != REQUIRED_LOCALE {
            self.ordered.remove(0);
        }
        self.ordered.retain(|id| id != locale);
        self.ordered.insert(0, locale.into());
    }

    pub(super) fn add(&mut self, locale: &str) {
        if !self.ordered.iter().any(|id| id == locale) {
            self.ordered.push(locale.into());
        }
    }

    pub(super) fn remove(&mut self, locale: &str) {
        if locale != REQUIRED_LOCALE {
            self.manual_order |= self.ordered[0] == locale;
            self.ordered.retain(|id| id != locale);
        }
    }

    pub(super) fn move_to(&mut self, locale: &str, index: usize) -> bool {
        let Some(old) = self.ordered.iter().position(|id| id == locale) else {
            return false;
        };
        if index == old || index >= self.ordered.len() {
            return false;
        }
        self.manual_order = true;
        let moved = self.ordered.remove(old);
        self.ordered.insert(index, moved);
        true
    }
}
