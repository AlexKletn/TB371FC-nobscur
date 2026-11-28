#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Descriptor(u32);

impl Descriptor {
    pub(super) const DEVICE: u8 = 0;
    pub(super) const PROFILE: u8 = 1;
    pub(super) const STRING: u8 = 3;
    pub(super) const FILE: u8 = 4;
    pub(super) const COMMAND: u8 = 21;
    pub(super) const PATCH: u8 = 5;
    pub(super) const BITFIELD: u8 = 16;
    pub(super) const DEFAULT: u8 = 17;

    pub const fn decode(bytes: [u8; 4]) -> Self {
        Self(u32::from_le_bytes(bytes))
    }

    pub const fn kind(self) -> u8 {
        (self.0 >> 24) as u8
    }

    pub const fn offset_bytes(self) -> usize {
        (self.0 & 0x00ff_ffff) as usize
    }
}
