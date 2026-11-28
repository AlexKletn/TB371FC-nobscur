use crate::{
    PlaybackError, RegisterBus, Tfa9894,
    container::ProfileSelection,
    dsp::{Delay, Mailbox, RawBus},
};

const SYSTEM_CONTROL: u8 = 0x00;
const MANAGER_CONTROL: u8 = 0x01;
const STATUS: u8 = 0x10;
const TDM_CONTROL: u8 = 0x20;
const TDM_ENABLED: u16 = 1;
const TDM_SPEAKER: u16 = 1 << 1;
const TDM_SOURCES: u16 = 0x78;
const TDM_SLOT: u8 = 0x23;
const SLOT_MASK: u16 = 0x0f;
const MUTE_CONTROL: u8 = 0x51;
const MUTE: u16 = 1 << 3;
const POWER_DOWN: u16 = 1;
const DSP_ENABLED: u16 = 1 << 2;
const SBSL: u16 = 1 << 5;
const MANAGER_CONFIGURED: u16 = 1 << 2;
const OPEN_MTP: u16 = 1 << 14;
const CLOCK_STABLE: u16 = 1 << 6;
const DSP_COLD_START: u16 = 1 << 9;
const DSP_CONTROL: u8 = 0x90;
const DSP_RESET: u16 = 1;
const DSP_BOOT_COUNT_ADDRESS: u16 = 512;
const IRQ_CLEAR_REGISTERS: [u8; 3] = [0x44, 0x45, 0x46];

impl<Bus: RegisterBus> Tfa9894<Bus> {
    pub fn configure_playback(&mut self) -> Result<(), PlaybackError<Bus::Error>> {
        self.update_playback_register(TDM_CONTROL, TDM_SPEAKER | TDM_SOURCES, TDM_SPEAKER)?;
        self.update_playback_register(SYSTEM_CONTROL, POWER_DOWN, 0)?;
        self.mute()
    }

    pub fn resume_playback(
        &mut self,
        slot: Option<u8>,
        delay: &mut impl Delay,
    ) -> Result<bool, PlaybackError<Bus::Error>> {
        let system = self.bus.read(SYSTEM_CONTROL).map_err(PlaybackError::Bus)?;
        if system & (SBSL | POWER_DOWN) != SBSL {
            return Ok(false);
        }
        let status = self.bus.read(STATUS).map_err(PlaybackError::Bus)?;
        if status & DSP_COLD_START != 0 {
            return Ok(false);
        }
        if system & DSP_ENABLED != 0
            && self.bus.read(DSP_CONTROL).map_err(PlaybackError::Bus)? & DSP_RESET != 0
        {
            return Ok(false);
        }

        self.wait_for_clock(delay)?;
        match slot {
            Some(slot) if self.receive_slot().map_err(PlaybackError::Bus)? != slot => {
                self.set_receive_slot(slot)?;
            }
            _ => {}
        }
        self.update_playback_register(MUTE_CONTROL, MUTE, 0)?;
        Ok(true)
    }

    fn wait_for_clock(&mut self, delay: &mut impl Delay) -> Result<(), PlaybackError<Bus::Error>> {
        for attempt in 0..=50 {
            if self.bus.read(STATUS).map_err(PlaybackError::Bus)? & CLOCK_STABLE != 0 {
                return Ok(());
            }
            if attempt < 50 {
                delay.sleep_us(1_000, 1_000);
            }
        }
        Err(PlaybackError::ClockTimeout)
    }

    pub fn speaker_volume(&mut self) -> Result<u8, Bus::Error> {
        self.bus
            .read(MUTE_CONTROL)
            .map(|value| u8::MAX - (value >> 8) as u8)
    }

    pub fn set_speaker_volume(&mut self, volume: u8) -> Result<bool, PlaybackError<Bus::Error>> {
        self.update_register(MUTE_CONTROL, 0xff00, u16::from(u8::MAX - volume) << 8)
    }

    pub fn speaker_enabled(&mut self) -> Result<bool, Bus::Error> {
        self.bus
            .read(TDM_CONTROL)
            .map(|value| value & TDM_SPEAKER != 0)
    }

    pub fn set_speaker_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<bool, PlaybackError<Bus::Error>> {
        self.update_register(TDM_CONTROL, TDM_SPEAKER, u16::from(enabled) * TDM_SPEAKER)
    }

    pub fn receive_slot(&mut self) -> Result<u8, Bus::Error> {
        self.bus
            .read(TDM_SLOT)
            .map(|value| (value & SLOT_MASK) as u8)
    }

    pub fn mute(&mut self) -> Result<(), PlaybackError<Bus::Error>> {
        self.update_playback_register(MUTE_CONTROL, MUTE, MUTE)
    }

    pub fn set_receive_slot(&mut self, slot: u8) -> Result<(), PlaybackError<Bus::Error>> {
        if u16::from(slot) > SLOT_MASK {
            return Err(PlaybackError::InvalidSlot);
        }
        self.update_playback_register(TDM_CONTROL, TDM_ENABLED, 0)?;
        let set_slot = self.update_playback_register(TDM_SLOT, SLOT_MASK, u16::from(slot));
        let enable_tdm = self.update_playback_register(TDM_CONTROL, TDM_ENABLED, TDM_ENABLED);
        set_slot.and(enable_tdm)
    }

    fn update_playback_register(
        &mut self,
        register: u8,
        mask: u16,
        value: u16,
    ) -> Result<(), PlaybackError<Bus::Error>> {
        self.update_register(register, mask, value).map(|_| ())
    }

    fn update_register(
        &mut self,
        register: u8,
        mask: u16,
        value: u16,
    ) -> Result<bool, PlaybackError<Bus::Error>> {
        let current = self.bus.read(register).map_err(PlaybackError::Bus)?;
        let next = (current & !mask) | (value & mask);
        if current != next {
            self.bus.write(register, next).map_err(PlaybackError::Bus)?;
        }
        Ok(current != next)
    }
}

impl<Bus: RawBus> Tfa9894<Bus> {
    pub fn start_playback(
        &mut self,
        profile: &ProfileSelection<'_>,
        slot: Option<u8>,
        delay: &mut impl Delay,
    ) -> Result<(), PlaybackError<Bus::Error>> {
        if slot.is_some_and(|slot| u16::from(slot) > SLOT_MASK) {
            return Err(PlaybackError::InvalidSlot);
        }
        let result = self.enable_playback(profile, slot, delay);
        if result.is_err() {
            let _ = self.mute();
            let _ = self.update_playback_register(MANAGER_CONTROL, OPEN_MTP, 0);
        }
        result
    }

    fn enable_playback(
        &mut self,
        profile: &ProfileSelection<'_>,
        slot: Option<u8>,
        delay: &mut impl Delay,
    ) -> Result<(), PlaybackError<Bus::Error>> {
        for register in IRQ_CLEAR_REGISTERS {
            self.bus
                .write(register, u16::MAX)
                .map_err(PlaybackError::Bus)?;
        }
        self.update_playback_register(SYSTEM_CONTROL, SBSL, 0)?;
        self.update_playback_register(MANAGER_CONTROL, MANAGER_CONFIGURED, MANAGER_CONFIGURED)?;
        self.update_playback_register(SYSTEM_CONTROL, POWER_DOWN, 0)?;
        self.wait_for_clock(delay)?;
        self.update_playback_register(MANAGER_CONTROL, OPEN_MTP, OPEN_MTP)?;
        if self.bus.read(SYSTEM_CONTROL).map_err(PlaybackError::Bus)? & DSP_ENABLED != 0 {
            self.start_dsp(profile, delay)?;
        }
        self.update_playback_register(SYSTEM_CONTROL, POWER_DOWN, 0)?;
        self.update_playback_register(MANAGER_CONTROL, MANAGER_CONFIGURED, MANAGER_CONFIGURED)?;
        self.update_playback_register(SYSTEM_CONTROL, SBSL, SBSL)?;
        self.update_playback_register(MANAGER_CONTROL, OPEN_MTP, 0)?;
        if let Some(slot) = slot {
            self.set_receive_slot(slot)?;
        }
        self.update_playback_register(MUTE_CONTROL, MUTE, 0)
    }

    fn start_dsp(
        &mut self,
        profile: &ProfileSelection<'_>,
        delay: &mut impl Delay,
    ) -> Result<(), PlaybackError<Bus::Error>> {
        self.load_dsp_patches(profile).map_err(PlaybackError::Dsp)?;
        Mailbox::write_x_word(&mut self.bus, DSP_BOOT_COUNT_ADDRESS, 0)
            .map_err(PlaybackError::Dsp)?;
        self.update_playback_register(DSP_CONTROL, DSP_RESET, 0)?;
        delay.sleep_us(1_000, 2_000);
        self.load_dsp_settings(profile, delay)
            .map_err(PlaybackError::Dsp)
    }
}

#[cfg(test)]
#[path = "playback.tests.rs"]
mod tests;
