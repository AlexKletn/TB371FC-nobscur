use super::{ContainerError, VstepMessage};

pub struct Vstep<'a> {
    messages: &'a [u8],
    count: u8,
}

impl<'a> Vstep<'a> {
    pub fn first_step(bytes: &'a [u8]) -> Result<Self, ContainerError> {
        let [_, _, _, count, registers, tail @ ..] = bytes else {
            return Err(ContainerError::Truncated);
        };
        if *count == 0 {
            return Err(ContainerError::InvalidDescriptor);
        }
        let messages = tail
            .get(usize::from(*registers) * 4..)
            .ok_or(ContainerError::Truncated)?;
        let (&count, messages) = messages.split_first().ok_or(ContainerError::Truncated)?;
        let mut remaining = messages;
        for _ in 0..count {
            remaining = Self::split_message(remaining)
                .ok_or(ContainerError::Truncated)?
                .1;
        }
        Ok(Self { messages, count })
    }

    pub fn messages(&self) -> impl Iterator<Item = VstepMessage<'a>> + '_ {
        let mut remaining = self.messages;
        core::iter::from_fn(move || {
            let (message, tail) = Self::split_message(remaining)?;
            remaining = tail;
            Some(message)
        })
        .take(usize::from(self.count))
        .filter(|message| message.kind != 3)
    }

    fn split_message(bytes: &[u8]) -> Option<(VstepMessage<'_>, &[u8])> {
        let ([kind, high, middle, low], payload) = bytes.split_first_chunk::<4>()?;
        let length = u32::from_be_bytes([0, *high, *middle, *low]) as usize;
        let length = if *kind == 3 {
            length
        } else {
            length.checked_mul(3)?
        };
        if *kind != 3 && length == 0 {
            return None;
        }
        let (bytes, tail) = payload.split_at_checked(length)?;
        Some((VstepMessage { kind: *kind, bytes }, tail))
    }
}
