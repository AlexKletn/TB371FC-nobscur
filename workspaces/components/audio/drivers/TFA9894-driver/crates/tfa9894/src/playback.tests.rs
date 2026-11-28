use super::*;

struct PlaybackBus {
    tdm_control: u16,
    slot: u16,
    mute_control: u16,
    fail_slot_write: bool,
    status: u16,
}

impl RegisterBus for PlaybackBus {
    type Error = u8;

    fn read(&mut self, register: u8) -> Result<u16, Self::Error> {
        match register {
            0x03 => Ok(0x1a94),
            SYSTEM_CONTROL => Ok(SBSL | DSP_ENABLED),
            DSP_CONTROL => Ok(0),
            STATUS => Ok(self.status),
            TDM_CONTROL => Ok(self.tdm_control),
            TDM_SLOT => Ok(self.slot),
            MUTE_CONTROL => Ok(self.mute_control),
            _ => panic!("unexpected register {register:#x}"),
        }
    }

    fn write(&mut self, register: u8, value: u16) -> Result<(), Self::Error> {
        match register {
            TDM_CONTROL => self.tdm_control = value,
            TDM_SLOT => {
                assert_eq!(self.tdm_control & TDM_ENABLED, 0);
                if self.fail_slot_write {
                    return Err(TDM_SLOT);
                }
                self.slot = value;
            }
            MUTE_CONTROL => self.mute_control = value,
            _ => panic!("unexpected register {register:#x}"),
        }
        Ok(())
    }
}

#[test]
fn restores_tdm_after_a_failed_slot_write() {
    let mut amplifier = Tfa9894::probe(PlaybackBus {
        tdm_control: TDM_ENABLED | TDM_SPEAKER,
        slot: 0x0842,
        mute_control: MUTE,
        fail_slot_write: true,
        status: CLOCK_STABLE,
    })
    .unwrap();

    assert_eq!(
        amplifier.set_receive_slot(3),
        Err(PlaybackError::Bus(TDM_SLOT))
    );
    assert_eq!(amplifier.receive_slot(), Ok(2));
    assert_eq!(amplifier.into_bus().tdm_control, TDM_ENABLED | TDM_SPEAKER);
}

#[test]
fn sets_attenuation_without_unmuting_the_speaker() {
    let mut amplifier = Tfa9894::probe(PlaybackBus {
        tdm_control: TDM_ENABLED,
        slot: 0,
        mute_control: MUTE,
        fail_slot_write: false,
        status: CLOCK_STABLE,
    })
    .unwrap();

    assert_eq!(amplifier.set_speaker_volume(175), Ok(true));
    assert_eq!(amplifier.set_speaker_volume(175), Ok(false));
    assert_eq!(amplifier.speaker_volume(), Ok(175));
    assert_eq!(amplifier.into_bus().mute_control, 0x5000 | MUTE);
}

struct StableClock;

impl Delay for StableClock {
    fn sleep_us(&mut self, _: u32, _: u32) {
        panic!("the amplifier already has a stable clock");
    }
}

#[test]
fn resumes_a_running_dsp_without_reconfiguring_the_slot() {
    let mut amplifier = Tfa9894::probe(PlaybackBus {
        tdm_control: TDM_ENABLED,
        slot: 2,
        mute_control: MUTE,
        fail_slot_write: true,
        status: CLOCK_STABLE,
    })
    .unwrap();
    assert_eq!(
        amplifier.resume_playback(Some(2), &mut StableClock),
        Ok(true)
    );
    assert_eq!(amplifier.into_bus().mute_control, 0);
}

#[test]
fn cold_dsp_stays_muted_for_full_startup() {
    let mut amplifier = Tfa9894::probe(PlaybackBus {
        tdm_control: TDM_ENABLED,
        slot: 2,
        mute_control: MUTE,
        fail_slot_write: true,
        status: CLOCK_STABLE | DSP_COLD_START,
    })
    .unwrap();
    assert_eq!(
        amplifier.resume_playback(Some(2), &mut StableClock),
        Ok(false)
    );
    assert_eq!(amplifier.into_bus().mute_control, MUTE);
}
