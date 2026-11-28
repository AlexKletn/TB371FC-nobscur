use super::{ContainerError, Descriptor, ProfileSelection};

pub struct Container<'a> {
    bytes: &'a [u8],
    index: &'a [u8],
}

impl<'a> Container<'a> {
    const HEADER_BYTES: usize = 46;
    const DEVICE_HEADER_BYTES: usize = 12;
    const PROFILE_HEADER_BYTES: usize = 8;

    pub fn parse(bytes: &'a [u8]) -> Result<Self, ContainerError> {
        let header = bytes
            .get(..Self::HEADER_BYTES)
            .ok_or(ContainerError::Truncated)?;
        if &header[..2] != b"PM" {
            return Err(ContainerError::InvalidHeader);
        }
        let device_count = u16::from_le_bytes([header[40], header[41]]) as usize;
        let index = bytes
            .get(Self::HEADER_BYTES..Self::HEADER_BYTES + device_count * 4)
            .ok_or(ContainerError::Truncated)?;
        Ok(Self { bytes, index })
    }

    pub fn select(&self, address: u8, name: &[u8]) -> Result<ProfileSelection<'a>, ContainerError> {
        let mut device_found = false;
        for descriptor in Self::descriptors(self.index) {
            if descriptor.kind() != Descriptor::DEVICE {
                return Err(ContainerError::InvalidDescriptor);
            }
            let device = self.tail(descriptor)?;
            let header = device
                .get(..Self::DEVICE_HEADER_BYTES)
                .ok_or(ContainerError::Truncated)?;
            if header[2] != address {
                continue;
            }
            device_found = true;
            let device_items = Self::items(device, Self::DEVICE_HEADER_BYTES)?;
            for profile in
                Self::descriptors(device_items).filter(|item| item.kind() == Descriptor::PROFILE)
            {
                let profile = self.tail(profile)?;
                let header = profile
                    .get(..Self::PROFILE_HEADER_BYTES)
                    .ok_or(ContainerError::Truncated)?;
                let name_descriptor =
                    Descriptor::decode([header[4], header[5], header[6], header[7]]);
                if name_descriptor.kind() != Descriptor::STRING {
                    return Err(ContainerError::InvalidDescriptor);
                }
                if self.string(name_descriptor)? == name {
                    return Ok(ProfileSelection::new(
                        self.bytes,
                        device_items,
                        Self::items(profile, Self::PROFILE_HEADER_BYTES)?,
                    ));
                }
            }
        }

        if device_found {
            Err(ContainerError::ProfileNotFound)
        } else {
            Err(ContainerError::DeviceNotFound)
        }
    }

    pub(super) fn descriptors(bytes: &[u8]) -> impl Iterator<Item = Descriptor> + '_ {
        bytes
            .chunks_exact(4)
            .map(|word| Descriptor::decode([word[0], word[1], word[2], word[3]]))
    }

    fn tail(&self, descriptor: Descriptor) -> Result<&'a [u8], ContainerError> {
        self.bytes
            .get(descriptor.offset_bytes()..)
            .ok_or(ContainerError::Truncated)
    }

    fn string(&self, descriptor: Descriptor) -> Result<&'a [u8], ContainerError> {
        let bytes = self.tail(descriptor)?;
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(ContainerError::Truncated)?;
        Ok(&bytes[..end])
    }

    fn items(bytes: &[u8], header_size: usize) -> Result<&[u8], ContainerError> {
        let count = usize::from(bytes[0]);
        bytes
            .get(header_size..header_size + count * 4)
            .ok_or(ContainerError::Truncated)
    }
}
