use crate::RegisterBus;

pub trait RawBus: RegisterBus {
    fn read_register_bytes(&mut self, register: u8, bytes: &mut [u8]) -> Result<(), Self::Error>;
    fn write_register_bytes(&mut self, register: u8, bytes: &[u8]) -> Result<(), Self::Error>;
    fn write_frame(&mut self, bytes: &[u8]) -> Result<(), Self::Error>;
}
