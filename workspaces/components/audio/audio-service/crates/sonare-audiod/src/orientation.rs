/// Имя ручки плагина. Величина производная: её задаёт служба, не человек.
pub const KNOB: &str = "Поворот";

/// Положение планшета, как его называет `iio-sensor-proxy`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    /// Верх устройства смотрит вверх.
    Normal,
    /// Поднят левый край: планшет повёрнут по часовой стрелке.
    LeftUp,
    /// Поднят правый край: против часовой стрелки.
    RightUp,
    /// Вверх ногами.
    BottomUp,
    /// Датчик молчит: не занят, не поддержан или служба не запущена.
    #[default]
    Undefined,
}

impl Orientation {
    /// Значение для ручки плагина.
    ///
    /// ⚠️ Числа те же, что у `sonare_dsp::Rotation::from_number`, и порядок
    /// здесь не случаен: подняв левый край, планшет поворачивают ПО часовой -
    /// левый край уходит наверх. Спутать легко, и звук тогда переставится в
    /// другую сторону, а на слух это почти незаметно.
    pub const fn number(self) -> Option<f32> {
        match self {
            Orientation::Normal => Some(0.0),
            Orientation::LeftUp => Some(1.0),
            Orientation::RightUp => Some(2.0),
            Orientation::BottomUp => Some(3.0),
            Orientation::Undefined => None,
        }
    }
}

pub fn parse(value: &str) -> Orientation {
    match value {
        "normal" => Orientation::Normal,
        "left-up" => Orientation::LeftUp,
        "right-up" => Orientation::RightUp,
        "bottom-up" => Orientation::BottomUp,
        _ => Orientation::Undefined,
    }
}

pub(crate) fn update(current: &mut Orientation, observed: Orientation) -> Option<Orientation> {
    if observed == Orientation::Undefined || observed == *current {
        return None;
    }
    *current = observed;
    Some(observed)
}

#[cfg(test)]
#[path = "orientation.tests.rs"]
mod tests;
