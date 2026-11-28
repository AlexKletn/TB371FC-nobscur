//! Описание составной части: то, что она сообщает о себе хосту.

use crate::port::{Kind, Port};

/// Описание составной части.
#[derive(Clone, Debug)]
pub struct Descriptor {
    /// Числовое опознание. Должно быть своим - хост различает части по нему.
    ///
    /// ⚠️ Полагающийся порядок - просить номер у распорядителя LADSPA. Пока не
    /// просили, берём из полосы, отведённой под своё и опытное (с 6000).
    pub id: u64,
    /// Короткое имя без пробелов: по нему часть зовут в настройках хоста.
    pub label: &'static str,
    /// Имя для человека.
    pub name: &'static str,
    pub author: &'static str,
    pub license: &'static str,
    pub ports: Vec<Port>,
}

impl Descriptor {
    /// Номера портов заданного вида, в порядке объявления.
    pub fn indices(&self, kind: Kind) -> Vec<usize> {
        self.ports
            .iter()
            .enumerate()
            .filter(|(_, p)| p.kind == kind)
            .map(|(i, _)| i)
            .collect()
    }

    /// Проверка описания на явные несуразности.
    ///
    /// ⚠️ Зовётся при сборке, а не в работе. Смысл - поймать опечатку в объявлении
    /// портов на сборочной машине, а не увидеть её как молчащий динамик.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.ports.is_empty() {
            return Err("портов нет вовсе");
        }
        if self.label.is_empty() || self.name.is_empty() {
            return Err("у части нет имени");
        }
        if self.label.contains(' ') {
            return Err("в короткое имя нельзя пробел");
        }
        if self.indices(Kind::AudioOut).is_empty() {
            return Err("звуковых выходов нет");
        }
        if self.ports.iter().any(|p| p.name.is_empty()) {
            return Err("у порта нет имени");
        }
        if self.ports.iter().any(|p| p.name.contains('\0')) {
            return Err("в имени порта нуль-байт");
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "descriptor.tests.rs"]
mod tests;
