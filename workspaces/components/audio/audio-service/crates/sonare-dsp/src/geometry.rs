const SPEED_OF_SOUND: f32 = 343.0;

/// За этим углом подавление перекрёстных путей перестаёт работать.
///
/// ⚠️ Не наше правило: способ требует «узкой пары» - до 24°. Шире - и звук от
/// левого динамика приходит к правому уху слишком рано и слишком громко, чтобы
/// его можно было вычесть.
pub const CANCELLATION_ANGLE_LIMIT: f32 = 24.0;

/// Размещение динамиков и слушателя. Всё в миллиметрах.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Geometry {
    /// Между левым и правым динамиком, по центрам решёток.
    pub horizontal_mm: f32,
    /// Между верхним и нижним динамиком одного края.
    pub vertical_mm: f32,
    /// От плоскости динамиков до слушателя.
    pub distance_mm: f32,
    /// Радиус головы слушателя.
    ///
    /// ⚠️ Через него считается разница хода до дальнего уха. Обычное среднее из
    /// литературы по слуху - 87,5 мм; у крупной головы больше, и задержка тоже.
    pub head_radius_mm: f32,
}

impl Geometry {
    /// Полуугол горизонтали: на сколько градусов динамик отклонён от середины.
    pub fn horizontal_angle(&self) -> f32 {
        half_angle(self.horizontal_mm, self.distance_mm)
    }

    /// Полуугол высоты.
    pub fn height_angle(&self) -> f32 {
        half_angle(self.vertical_mm, self.distance_mm)
    }

    /// Задержка перекрёстного пути, микросекунды.
    ///
    /// Формула Вудворта: звук до дальнего уха идёт в обход головы, и разница
    /// хода составляет `a · (θ + sin θ)`, где `a` - радиус головы.
    ///
    /// ⚠️ Это **вывод из геометрии**, а не подобранная величина.
    pub fn crosstalk_delay_us(&self) -> f32 {
        let angle = self.horizontal_angle().to_radians();
        if !angle.is_finite() || self.head_radius_mm <= 0.0 {
            return 0.0;
        }
        let raznica_hoda_mm = self.head_radius_mm * (angle + angle.sin());
        raznica_hoda_mm / 1000.0 / SPEED_OF_SOUND * 1e6
    }

    /// Годится ли размещение для подавления перекрёстных путей.
    ///
    /// ⚠️ Если нет - виртуализацию включать бессмысленно: она даст окраску без
    /// расширения. Об этом лучше знать заранее, чем гадать, почему не работает.
    pub fn suits_cancellation(&self) -> bool {
        self.sane() && self.horizontal_angle() < CANCELLATION_ANGLE_LIMIT
    }

    /// Все ли величины осмысленны.
    pub fn sane(&self) -> bool {
        [
            self.horizontal_mm,
            self.vertical_mm,
            self.distance_mm,
            self.head_radius_mm,
        ]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0)
    }
}

/// Полуугол, под которым видна половина разноса с заданного расстояния.
fn half_angle(spacing_mm: f32, distance_mm: f32) -> f32 {
    if !spacing_mm.is_finite() || !distance_mm.is_finite() || distance_mm <= 0.0 {
        return 0.0;
    }
    (spacing_mm.abs() / 2.0 / distance_mm).atan().to_degrees()
}

#[cfg(test)]
#[path = "geometry.tests.rs"]
mod tests;
