//! Поворот планшета: перестановка позиций кадра.
//!
//! Динамики привинчены к корпусу, а «левый» и «правый» - это про то, как планшет
//! держат. Значит при повороте меняется соответствие каналов позициям кадра.
//!
//! ⚠️ Перестановки здесь НЕ подобраны, а выведены из расположения. Динамики в осях
//! устройства (x вправо, y вверх):
//!
//! ```text
//!     поз.0 (-1, +1)  верхний левый      поз.1 (+1, +1)  верхний правый
//!     поз.2 (-1, -1)  нижний левый       поз.3 (+1, -1)  нижний правый
//! ```
//!
//! Соответствие позиций динамикам измерено на устройстве, разбор -
//! `spec/04-amps-registry.md`.

/// Как держат планшет.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rotation {
    /// Как есть: верх устройства смотрит вверх.
    #[default]
    Straight,
    /// Планшет повёрнут по часовой стрелке: верх устройства смотрит вправо.
    Clockwise,
    /// Планшет повёрнут против часовой стрелки: верх смотрит влево.
    CounterClockwise,
    /// Вверх ногами.
    UpsideDown,
}

impl Rotation {
    /// Перестановка: `[i]` - позиция кадра, куда идёт i-й канал.
    ///
    /// Каналы нумерованы по тому, где они должны оказаться для слушателя:
    /// 0 - слева сверху, 1 - справа сверху, 2 - слева снизу, 3 - справа снизу.
    pub const fn permutation(self) -> [usize; 4] {
        match self {
            Rotation::Straight => [0, 1, 2, 3],
            Rotation::Clockwise => [2, 0, 3, 1],
            Rotation::CounterClockwise => [1, 3, 0, 2],
            Rotation::UpsideDown => [3, 2, 1, 0],
        }
    }

    /// Держат ли планшет боком.
    ///
    /// ⚠️ Нужно не для перестановки, а для синтеза низа: у стока ландшафт и портрет
    /// отличаются усилениями гармоник, см. `implementation/04-processor.md`.
    pub const fn sideways(self) -> bool {
        matches!(self, Rotation::Clockwise | Rotation::CounterClockwise)
    }

    /// Разбор управляющего входа. Всё, что вне 0..=3, считается «прямо».
    pub fn from_number(n: i32) -> Self {
        match n {
            1 => Rotation::Clockwise,
            2 => Rotation::CounterClockwise,
            3 => Rotation::UpsideDown,
            _ => Rotation::Straight,
        }
    }

    pub const ALL: [Rotation; 4] = [
        Rotation::Straight,
        Rotation::Clockwise,
        Rotation::CounterClockwise,
        Rotation::UpsideDown,
    ];
}

#[cfg(test)]
#[path = "rotation.tests.rs"]
mod tests;
