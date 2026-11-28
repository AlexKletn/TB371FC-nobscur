//! Описание одного порта - удобным для нас образом.

use crate::abi;

/// Что за порт.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Звук внутрь: буфер отсчётов на кадр.
    AudioIn,
    /// Звук наружу.
    AudioOut,
    /// Ручка: одно число, которое хост может менять между кадрами.
    Control,
}

/// Какое значение хост подставит, если пользователь ничего не задал.
///
/// ⚠️ Выбор нарочно скудный: LADSPA умеет только эти. Задать «по умолчанию 0,7»
/// нельзя - можно лишь выбрать из перечисленного. Потому пределы порта стоит
/// подбирать так, чтобы нужное значение попадало в одну из этих точек.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultValue {
    Lower,
    Nizhe,
    Seredina,
    Vyshe,
    Upper,
    Zero,
    Edinica,
}

/// Порт.
#[derive(Clone, Debug)]
pub struct Port {
    pub name: &'static str,
    pub kind: Kind,
    /// Пределы значения. Для звуковых портов не нужны.
    pub limits: Option<(f32, f32)>,
    pub default: Option<DefaultValue>,
    /// Значение целое: хост покажет ступенчатую ручку.
    pub whole: bool,
    /// Значение - да/нет.
    pub switch: bool,
}

impl Port {
    pub fn audio_in(name: &'static str) -> Self {
        Self::audio(name, Kind::AudioIn)
    }

    pub fn audio_out(name: &'static str) -> Self {
        Self::audio(name, Kind::AudioOut)
    }

    fn audio(name: &'static str, kind: Kind) -> Self {
        Self {
            name,
            kind,
            limits: None,
            default: None,
            whole: false,
            switch: false,
        }
    }

    /// Ручка с пределами.
    pub fn knob(name: &'static str, from: f32, to: f32, default: DefaultValue) -> Self {
        Self {
            name,
            kind: Kind::Control,
            limits: Some((from, to)),
            default: Some(default),
            whole: false,
            switch: false,
        }
    }

    /// Ручка с целыми ступенями: например номер поворота.
    pub fn stages(name: &'static str, from: i32, to: i32, default: DefaultValue) -> Self {
        Self {
            whole: true,
            ..Self::knob(name, from as f32, to as f32, default)
        }
    }

    /// Ручка «да/нет».
    pub fn toggle(name: &'static str, enabled: bool) -> Self {
        Self {
            switch: true,
            ..Self::knob(
                name,
                0.0,
                1.0,
                if enabled {
                    DefaultValue::Edinica
                } else {
                    DefaultValue::Zero
                },
            )
        }
    }

    /// Признаки порта для описателя.
    pub fn features(&self) -> i32 {
        match self.kind {
            Kind::AudioIn => abi::LADSPA_PORT_INPUT | abi::LADSPA_PORT_AUDIO,
            Kind::AudioOut => abi::LADSPA_PORT_OUTPUT | abi::LADSPA_PORT_AUDIO,
            Kind::Control => abi::LADSPA_PORT_INPUT | abi::LADSPA_PORT_CONTROL,
        }
    }

    /// Пределы порта для описателя.
    pub fn hint(&self) -> abi::LADSPA_PortRangeHint {
        let mut feature = 0;
        let (mut bass, mut treble) = (0.0, 0.0);

        if let Some((from, to)) = self.limits {
            feature |= abi::LADSPA_HINT_BOUNDED_BELOW | abi::LADSPA_HINT_BOUNDED_ABOVE;
            bass = from;
            treble = to;
        }
        if self.whole {
            feature |= abi::LADSPA_HINT_INTEGER;
        }
        if self.switch {
            feature |= abi::LADSPA_HINT_TOGGLED;
        }
        if let Some(by) = self.default {
            feature |= match by {
                DefaultValue::Lower => abi::LADSPA_HINT_DEFAULT_MINIMUM,
                DefaultValue::Nizhe => abi::LADSPA_HINT_DEFAULT_LOW,
                DefaultValue::Seredina => abi::LADSPA_HINT_DEFAULT_MIDDLE,
                DefaultValue::Vyshe => abi::LADSPA_HINT_DEFAULT_HIGH,
                DefaultValue::Upper => abi::LADSPA_HINT_DEFAULT_MAXIMUM,
                DefaultValue::Zero => abi::LADSPA_HINT_DEFAULT_0,
                DefaultValue::Edinica => abi::LADSPA_HINT_DEFAULT_1,
            };
        }

        abi::LADSPA_PortRangeHint {
            HintDescriptor: feature,
            LowerBound: bass,
            UpperBound: treble,
        }
    }
}

#[cfg(test)]
#[path = "port.tests.rs"]
mod tests;
