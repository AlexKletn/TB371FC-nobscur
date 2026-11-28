use crate::{
    InitializationError, ProbeError, ProfileError, RegisterBus, Revision,
    container::ProfileSelection,
};

pub struct Tfa9894<Bus> {
    pub(crate) bus: Bus,
    revision: Revision,
}

impl<Bus: RegisterBus> Tfa9894<Bus> {
    pub fn probe(mut bus: Bus) -> Result<Self, ProbeError<Bus::Error>> {
        let value = bus.read(Revision::REGISTER).map_err(ProbeError::Bus)?;
        let revision = Revision::decode(value).ok_or(ProbeError::UnsupportedRevision(value))?;
        Ok(Self { bus, revision })
    }

    pub fn initialize(&mut self) -> Result<(), InitializationError<Bus::Error>> {
        super::initialization::initialize(&mut self.bus, self.revision)
    }

    pub fn apply_profile(
        &mut self,
        profile: &ProfileSelection<'_>,
    ) -> Result<(), ProfileError<Bus::Error>> {
        for bitfield in profile.bitfields() {
            bitfield.map_err(ProfileError::Container)?;
        }
        for bitfield in profile.bitfields() {
            let bitfield = bitfield.map_err(ProfileError::Container)?;
            bitfield
                .apply(&mut self.bus)
                .map_err(|source| ProfileError::RegisterAccess {
                    register: bitfield.register(),
                    source,
                })?;
        }
        Ok(())
    }

    pub const fn revision(&self) -> Revision {
        self.revision
    }

    pub fn into_bus(self) -> Bus {
        self.bus
    }
}

impl<Bus: crate::dsp::RawBus> Tfa9894<Bus> {
    pub fn load_dsp_settings(
        &mut self,
        profile: &ProfileSelection<'_>,
        delay: &mut impl crate::dsp::Delay,
    ) -> Result<(), crate::dsp::DspError<Bus::Error>> {
        use crate::{
            container::DspFile,
            dsp::{DspError, Mailbox},
        };

        for file in profile.dsp_files() {
            file.map_err(DspError::Container)?;
        }
        for file in profile.dsp_files() {
            match file.map_err(DspError::Container)? {
                DspFile::Message(payload) => Mailbox::send(&mut self.bus, delay, payload)?,
                DspFile::VolumeSteps(steps) => {
                    const STATUS_REGISTER: u8 = 0x10;
                    const COLD_START: u16 = 1 << 9;
                    let cold =
                        self.bus.read(STATUS_REGISTER).map_err(DspError::Bus)? & COLD_START != 0;
                    for message in steps.messages() {
                        let command = if cold { message.cold_command() } else { None };
                        Mailbox::send_with_command(&mut self.bus, delay, message.bytes, command)?;
                    }
                }
                DspFile::Other => {}
            }
        }
        Ok(())
    }

    pub fn load_dsp_patches(
        &mut self,
        profile: &ProfileSelection<'_>,
    ) -> Result<(), crate::dsp::DspError<Bus::Error>> {
        use crate::dsp::DspError;
        let product_id = self.revision.raw().to_le_bytes()[0];
        for patch in profile.patches() {
            if !patch.map_err(DspError::Container)?.supports(product_id) {
                return Err(DspError::IncompatiblePatch);
            }
        }

        for patch in profile.patches() {
            for frame in patch.map_err(DspError::Container)?.chunks() {
                self.bus.write_frame(frame).map_err(DspError::Bus)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "amplifier.tests.rs"]
mod tests;
