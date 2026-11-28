use super::ContainerError;

pub struct PatchImage<'a> {
    product_id: u8,
    chunks: &'a [u8],
}

impl<'a> PatchImage<'a> {
    const FILE_HEADER_BYTES: usize = 36;
    const PATCH_HEADER_BYTES: usize = 6;

    pub fn parse(bytes: &'a [u8]) -> Result<Self, ContainerError> {
        let payload = bytes
            .get(Self::FILE_HEADER_BYTES..)
            .ok_or(ContainerError::Truncated)?;
        if !bytes.starts_with(b"PA") {
            return Err(ContainerError::InvalidDescriptor);
        }
        let header = payload
            .get(..Self::PATCH_HEADER_BYTES)
            .ok_or(ContainerError::Truncated)?;
        let chunks = &payload[Self::PATCH_HEADER_BYTES..];
        let mut remaining = chunks;
        if remaining.is_empty() {
            return Err(ContainerError::Truncated);
        }
        while !remaining.is_empty() {
            remaining = Self::split_chunk(remaining)
                .ok_or(ContainerError::Truncated)?
                .1;
        }
        Ok(Self {
            product_id: header[0],
            chunks,
        })
    }

    pub const fn supports(&self, product_id: u8) -> bool {
        self.product_id == 0xff || self.product_id == product_id
    }

    pub fn chunks(&self) -> impl Iterator<Item = &'a [u8]> {
        let mut remaining = self.chunks;
        core::iter::from_fn(move || {
            let (chunk, tail) = Self::split_chunk(remaining)?;
            remaining = tail;
            Some(chunk)
        })
    }

    fn split_chunk(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
        let (size, payload) = bytes.split_first_chunk::<2>()?;
        let size = usize::from(u16::from_le_bytes(*size));
        if size == 0 {
            return None;
        }
        payload.split_at_checked(size)
    }
}
