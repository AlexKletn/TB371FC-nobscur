// SPDX-License-Identifier: GPL-2.0-only

use crate::dsp::Delay;

unsafe extern "C" {
    fn tfa9894_sleep_us(min: u32, max: u32);
}

pub(crate) struct LinuxDelay;

impl Delay for LinuxDelay {
    fn sleep_us(&mut self, minimum_us: u32, maximum_us: u32) {
        // SAFETY: The ASoC playback callback runs in sleepable context.
        unsafe { tfa9894_sleep_us(minimum_us, maximum_us) }
    }
}
