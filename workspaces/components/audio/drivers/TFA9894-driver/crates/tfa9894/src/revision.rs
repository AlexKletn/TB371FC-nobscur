#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Revision(u16);

impl Revision {
    const PRODUCT_ID: u8 = 0x94;
    pub(crate) const REGISTER: u8 = 0x03;

    pub(crate) const fn decode(value: u16) -> Option<Self> {
        let [_, product_id] = value.to_be_bytes();
        if product_id != Self::PRODUCT_ID {
            return None;
        }
        Some(Self(value))
    }

    pub const fn raw(self) -> u16 {
        self.0
    }

    pub const fn silicon_revision(self) -> u8 {
        self.0.to_be_bytes()[0]
    }
}
