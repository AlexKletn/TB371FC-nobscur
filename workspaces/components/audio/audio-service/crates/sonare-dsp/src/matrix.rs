//! Разведение двух каналов на четыре.
//!
//! Заменяет заплатку `channelmix` в настройке PipeWire: та разводит, но обрабатывать
//! не умеет вовсе, а нам разведение нужно внутри цепи - до всего остального.

/// Матрица разведения: множитель на каждую пару «выход - вход».
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    /// `coeffs[выход][вход]`. Входов два (левый, правый), выходов четыре.
    coeffs: [[f32; 2]; 4],
}

impl Default for Matrix {
    /// То, что уже работает на устройстве: левый в позиции 0 и 2, правый в 1 и 3.
    ///
    /// ⚠️ Ослабления на 3 дБ, как в настройке Dolby, здесь НЕТ. У нас нет их довода,
    /// а запаса громкости на этом устройстве и так немного. Кому надо - задаёт сам.
    fn default() -> Self {
        Self {
            coeffs: [
                [1.0, 0.0], // позиция 0 - верхний левый
                [0.0, 1.0], // позиция 1 - верхний правый
                [1.0, 0.0], // позиция 2 - нижний левый
                [0.0, 1.0], // позиция 3 - нижний правый
            ],
        }
    }
}

impl Matrix {
    pub fn new(coeffs: [[f32; 2]; 4]) -> Self {
        Self { coeffs }
    }

    /// Та же раскладка, но с ослаблением каждого входа: как у Dolby при -3 дБ.
    pub fn s_oslableniem(db: f32) -> Self {
        let k = 10f32.powf(db / 20.0);
        let mut m = Self::default();
        for output in &mut m.coeffs {
            for input in output {
                *input *= k;
            }
        }
        m
    }

    pub fn koeficient(&self, output: usize, input: usize) -> f32 {
        self.coeffs[output][input]
    }

    /// Развести: два входных канала в четыре выходных.
    ///
    /// Длины буферов должны совпадать; лишнее не трогается.
    pub fn spread(&self, left: &[f32], right: &[f32], output: &mut [Vec<f32>; 4]) {
        let n = left.len().min(right.len());

        for (position, buffer) in output.iter_mut().enumerate() {
            let kl = self.coeffs[position][0];
            let kp = self.coeffs[position][1];

            for i in 0..n.min(buffer.len()) {
                buffer[i] = left[i] * kl + right[i] * kp;
            }
        }
    }
}

#[cfg(test)]
#[path = "matrix.tests.rs"]
mod tests;
