use crate::RegisterBus;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BitfieldWrite {
    register: u8,
    shift: u8,
    mask: u16,
    value: u16,
}

impl BitfieldWrite {
    pub const fn decode(bytes: [u8; 4]) -> Option<Self> {
        let [low, high, field, register] = bytes;
        let shift = field >> 4;
        let width = (field & 0x0f) + 1;
        if shift + width > 16 {
            return None;
        }
        let mask = (u16::MAX >> (16 - width)) << shift;
        Some(Self {
            register,
            shift,
            mask,
            value: u16::from_le_bytes([low, high]),
        })
    }

    pub const fn register(self) -> u8 {
        self.register
    }

    pub const fn merge(self, current: u16) -> u16 {
        (current & !self.mask) | ((self.value << self.shift) & self.mask)
    }

    pub fn apply<Bus: RegisterBus>(self, bus: &mut Bus) -> Result<(), Bus::Error> {
        let current = bus.read(self.register)?;
        let next = self.merge(current);
        if next != current {
            bus.write(self.register, next)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "bitfield_write.tests.rs"]
mod tests;
