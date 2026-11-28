//! Все величины цепи в одном месте.
//!
//! ⚠️ Собрано отдельно от самой цепи нарочно: настройка - это то, что приходит
//! снаружи (от управляющих входов плагина, из файла, от регуляторов), и меняется
//! она куда чаще, чем устройство обработки. Смешивать их - значит переписывать
//! цепь всякий раз, когда добавилась ручка.
//!
//! Каждая ступень описывает свои величины у себя, рядом с тем, что они настраивают.
//! Здесь только сборка.

use crate::OUTPUTS;
use crate::band::Band;
use crate::bass_boost::BassBoostSettings;
use crate::bass_synth::BassSynthSettings;
use crate::geometry::Geometry;
use crate::height::HeightSettings;
use crate::ieq::IeqSettings;
use crate::loudness::LoudnessSettings;
use crate::matrix::Matrix;
use crate::rotation::Rotation;
use crate::shuffler::ShufflerSettings;
use crate::speech::SpeechSettings;
use crate::virtualizer::VirtualizerSettings;

/// Настройка всей цепи.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Множитель до всего остального, дБ.
    pub pregain_db: f32,
    pub bass_synth: BassSynthSettings,
    pub bass_boost: BassBoostSettings,
    pub matrix: Matrix,
    pub ieq: IeqSettings,
    pub shuffler: ShufflerSettings,
    pub speech: SpeechSettings,
    pub virtualizer: VirtualizerSettings,
    pub height: HeightSettings,
    pub loudness: LoudnessSettings,
    /// Полосы выравнивания, по набору на каждый выходной канал.
    pub equalizer: [Vec<Band>; OUTPUTS],
    pub rotation: Rotation,
    /// ⚠️ Размещение динамиков и слушателя - всё, что меряется линейкой. Из него
    /// выводится задержка перекрёстного пути; ручкой это не задаётся нарочно,
    /// чтобы не заводить второй источник истины.
    pub geometry: Geometry,
}

impl Default for Settings {
    /// ⚠️ Начальное состояние честно **ничего не делает** со звуком, кроме
    /// разведения двух каналов на четыре. Так и задумано:
    ///
    ///   * выравнивание ровное - своих поправок пока нет, а чужие не подходят;
    ///   * синтез низа выключен - его надо слушать, а не включать вслепую;
    ///   * виртуализация и высота выключены - их тем более.
    ///
    /// То есть в исходном виде обработчик заменяет заплатку `channelmix` и не
    /// более того. Улучшение начинается с измерений.
    fn default() -> Self {
        Self {
            pregain_db: 0.0,
            bass_synth: BassSynthSettings::default(),
            bass_boost: BassBoostSettings::default(),
            matrix: Matrix::default(),
            ieq: IeqSettings::default(),
            shuffler: ShufflerSettings::default(),
            speech: SpeechSettings::default(),
            virtualizer: VirtualizerSettings::default(),
            height: HeightSettings::default(),
            loudness: LoudnessSettings::default(),
            equalizer: core::array::from_fn(|_| Band::even_grid()),
            rotation: Rotation::default(),
            geometry: Geometry::default(),
        }
    }
}

impl Settings {
    /// Множитель предусиления в разах.
    pub fn pregain(&self) -> f32 {
        10f32.powf(self.pregain_db / 20.0)
    }

    /// Задать усиление полосы на всех четырёх каналах разом.
    ///
    /// Годится для общей поправки; поканальные задаются напрямую.
    pub fn set_band_all(&mut self, id: usize, gain_db: f32) {
        for channel in &mut self.equalizer {
            if let Some(p) = channel.get_mut(id) {
                p.gain_db = gain_db;
            }
        }
    }

    /// Делает ли цепь хоть что-нибудь, кроме разведения каналов.
    pub fn does_anything(&self) -> bool {
        self.pregain_db != 0.0
            || self.bass_synth.enabled
            || (self.bass_boost.enabled && self.bass_boost.amount != 0.0)
            || (self.virtualizer.enabled && self.virtualizer.amount != 0.0)
            || (self.height.enabled && self.height.amount != 0.0)
            || (self.loudness.enabled && self.loudness.amount != 0.0)
            || (self.ieq.enabled && self.ieq.amount != 0.0)
            || (self.shuffler.enabled && self.shuffler.amount != 0.0)
            || (self.speech.enabled && self.speech.amount != 0.0)
            || self
                .equalizer
                .iter()
                .any(|k| k.iter().any(|p| p.gain_db.abs() > 0.01))
    }
}

#[cfg(test)]
#[path = "settings.tests.rs"]
mod tests;
