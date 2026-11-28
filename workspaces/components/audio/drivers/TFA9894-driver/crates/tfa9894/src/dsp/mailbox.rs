use super::{Delay, DspError, RawBus};

pub struct Mailbox;

impl Mailbox {
    const CONTROL: u8 = 0x90;
    const ADDRESS: u8 = 0x91;
    const MEMORY: u8 = 0x92;
    const STATUS: u8 = 0x93;
    const MEMORY_MODE_MASK: u16 = 0b1110;
    const X_MEMORY: u16 = 1 << 1;
    const INTERRUPT: u16 = 1 << 4;
    const REQUEST: u16 = 1 << 8;
    const ACK: u16 = 1 << 8;
    const WORD_BYTES: usize = 3;
    const CHUNK_BYTES: usize = 252;
    const POLL_COUNT: usize = 200;

    pub fn send<Bus: RawBus>(
        bus: &mut Bus,
        delay: &mut impl Delay,
        message: &[u8],
    ) -> Result<(), DspError<Bus::Error>> {
        Self::send_with_command(bus, delay, message, None)
    }

    pub(crate) fn send_with_command<Bus: RawBus>(
        bus: &mut Bus,
        delay: &mut impl Delay,
        message: &[u8],
        command: Option<u8>,
    ) -> Result<(), DspError<Bus::Error>> {
        if message.is_empty() || !message.len().is_multiple_of(Self::WORD_BYTES) {
            return Err(DspError::InvalidMessageLength);
        }
        let control = Self::select_x_memory(bus, 1)?;
        let mut chunks = message.chunks(Self::CHUNK_BYTES);
        if let Some(command) = command {
            let first = chunks.next().ok_or(DspError::InvalidMessageLength)?;
            let mut encoded = [0; Self::CHUNK_BYTES];
            let payload = &mut encoded[..first.len()];
            payload.copy_from_slice(first);
            payload[2] = command;
            bus.write_register_bytes(Self::MEMORY, payload)
                .map_err(DspError::Bus)?;
        }
        for chunk in chunks {
            bus.write_register_bytes(Self::MEMORY, chunk)
                .map_err(DspError::Bus)?;
        }
        bus.write(Self::CONTROL, control | Self::REQUEST | Self::INTERRUPT)
            .map_err(DspError::Bus)?;

        for _ in 0..Self::POLL_COUNT {
            if bus.read(Self::STATUS).map_err(DspError::Bus)? & Self::ACK != 0 {
                return Self::wait_response(bus, delay);
            }
            delay.sleep_us(100, 200);
        }
        Err(DspError::AcknowledgeTimeout)
    }

    pub fn write_x_word<Bus: RawBus>(
        bus: &mut Bus,
        address: u16,
        value: u32,
    ) -> Result<(), DspError<Bus::Error>> {
        Self::select_x_memory(bus, address)?;
        bus.write_register_bytes(Self::MEMORY, &value.to_be_bytes()[1..])
            .map_err(DspError::Bus)
    }

    fn select_x_memory<Bus: RawBus>(
        bus: &mut Bus,
        address: u16,
    ) -> Result<u16, DspError<Bus::Error>> {
        let control = (bus.read(Self::CONTROL).map_err(DspError::Bus)? & !Self::MEMORY_MODE_MASK)
            | Self::X_MEMORY;
        bus.write(Self::CONTROL, control).map_err(DspError::Bus)?;
        bus.write(Self::ADDRESS, address).map_err(DspError::Bus)?;
        Ok(control)
    }

    fn wait_response<Bus: RawBus>(
        bus: &mut Bus,
        delay: &mut impl Delay,
    ) -> Result<(), DspError<Bus::Error>> {
        for _ in 0..Self::POLL_COUNT {
            Self::select_x_memory(bus, 0)?;
            let mut word = [0; Self::WORD_BYTES];
            bus.read_register_bytes(Self::MEMORY, &mut word)
                .map_err(DspError::Bus)?;
            let [high, middle, low] = word;
            let response = i32::from_be_bytes([high, middle, low, 0]) >> 8;
            match response {
                0 => return Ok(()),
                1 | -1 => delay.sleep_us(200, 400),
                error => return Err(DspError::Rejected(error)),
            }
        }
        Err(DspError::ResponseTimeout)
    }
}

#[cfg(test)]
#[path = "mailbox.tests.rs"]
mod tests;
