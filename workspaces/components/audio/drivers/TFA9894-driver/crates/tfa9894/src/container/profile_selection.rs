use super::{BitfieldWrite, Container, ContainerError, Descriptor, DspFile, PatchImage};

pub struct ProfileSelection<'a> {
    bytes: &'a [u8],
    device_items: &'a [u8],
    profile_items: &'a [u8],
}

impl<'a> ProfileSelection<'a> {
    pub(super) const fn new(
        bytes: &'a [u8],
        device_items: &'a [u8],
        profile_items: &'a [u8],
    ) -> Self {
        Self {
            bytes,
            device_items,
            profile_items,
        }
    }

    pub fn device_items(&self) -> impl Iterator<Item = Descriptor> + '_ {
        Container::descriptors(self.device_items)
    }

    pub fn profile_items(&self) -> impl Iterator<Item = Descriptor> + '_ {
        Container::descriptors(self.profile_items)
            .take_while(|item| item.kind() != Descriptor::DEFAULT)
    }

    pub fn patches(&self) -> impl Iterator<Item = Result<PatchImage<'a>, ContainerError>> + '_ {
        self.device_items()
            .chain(self.profile_items())
            .filter(|item| item.kind() == Descriptor::PATCH)
            .map(|item| PatchImage::parse(self.embedded_file(item)?))
    }

    pub fn dsp_files(&self) -> impl Iterator<Item = Result<DspFile<'a>, ContainerError>> + '_ {
        self.device_items()
            .chain(self.profile_items())
            .filter_map(|item| match item.kind() {
                Descriptor::FILE => Some(self.embedded_file(item).and_then(DspFile::parse)),
                Descriptor::COMMAND => Some(self.embedded_command(item).and_then(DspFile::command)),
                _ => None,
            })
    }

    fn embedded_command(&self, descriptor: Descriptor) -> Result<&'a [u8], ContainerError> {
        let start = descriptor.offset_bytes();
        let header = self
            .bytes
            .get(start..start + 2)
            .ok_or(ContainerError::Truncated)?;
        let size = usize::from(u16::from_le_bytes([header[0], header[1]]));
        self.bytes
            .get(start + 2..start + 2 + size)
            .ok_or(ContainerError::Truncated)
    }

    fn embedded_file(&self, descriptor: Descriptor) -> Result<&'a [u8], ContainerError> {
        let start = descriptor.offset_bytes();
        let header = self
            .bytes
            .get(start..start + 8)
            .ok_or(ContainerError::Truncated)?;
        let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let end = (start + 8)
            .checked_add(size)
            .ok_or(ContainerError::Truncated)?;
        self.bytes
            .get(start + 8..end)
            .ok_or(ContainerError::Truncated)
    }

    pub fn bitfields(&self) -> impl Iterator<Item = Result<BitfieldWrite, ContainerError>> + '_ {
        self.device_items()
            .chain(self.profile_items())
            .filter(|item| item.kind() == Descriptor::BITFIELD)
            .map(|item| {
                let start = item.offset_bytes();
                let word = self
                    .bytes
                    .get(start..start + 4)
                    .ok_or(ContainerError::Truncated)?;
                BitfieldWrite::decode([word[0], word[1], word[2], word[3]])
                    .ok_or(ContainerError::InvalidBitfield)
            })
    }
}
