use super::{ContainerError, Vstep};

pub enum DspFile<'a> {
    Message(&'a [u8]),
    VolumeSteps(Vstep<'a>),
    Other,
}

impl<'a> DspFile<'a> {
    const HEADER_BYTES: usize = 36;
    const SPEAKER_MESSAGE_OFFSET: usize = 76;

    pub(super) fn parse(bytes: &'a [u8]) -> Result<Self, ContainerError> {
        let payload = bytes
            .get(Self::HEADER_BYTES..)
            .ok_or(ContainerError::Truncated)?;
        match &bytes[..2] {
            b"SP" => Self::command(
                bytes
                    .get(Self::SPEAKER_MESSAGE_OFFSET..)
                    .ok_or(ContainerError::Truncated)?,
            ),
            b"MG" => Self::command(payload),
            b"VP" => Ok(Self::VolumeSteps(Vstep::first_step(payload)?)),
            _ => Ok(Self::Other),
        }
    }

    pub(super) fn command(bytes: &'a [u8]) -> Result<Self, ContainerError> {
        if bytes.is_empty() || !bytes.len().is_multiple_of(3) {
            return Err(ContainerError::InvalidDescriptor);
        }
        Ok(Self::Message(bytes))
    }
}
