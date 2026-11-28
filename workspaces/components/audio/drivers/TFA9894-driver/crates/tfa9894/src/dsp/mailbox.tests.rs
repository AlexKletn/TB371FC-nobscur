use super::*;
use crate::RegisterBus;

#[derive(Default)]
struct Bus {
    acknowledge: bool,
    response_reads: usize,
    chunks: [usize; 2],
    writes: usize,
}

impl RegisterBus for Bus {
    type Error = ();

    fn read(&mut self, register: u8) -> Result<u16, ()> {
        Ok(if register == 0x93 && self.acknowledge {
            0x100
        } else {
            0
        })
    }

    fn write(&mut self, _: u8, _: u16) -> Result<(), ()> {
        Ok(())
    }
}

impl RawBus for Bus {
    fn read_register_bytes(&mut self, register: u8, bytes: &mut [u8]) -> Result<(), ()> {
        assert_eq!(register, 0x92);
        bytes.copy_from_slice(if self.response_reads == 0 {
            &[0, 0, 1]
        } else {
            &[0xff, 0xff, 0xfe]
        });
        self.response_reads += 1;
        Ok(())
    }

    fn write_register_bytes(&mut self, register: u8, bytes: &[u8]) -> Result<(), ()> {
        assert_eq!(register, 0x92);
        self.chunks[self.writes] = bytes.len();
        self.writes += 1;
        Ok(())
    }

    fn write_frame(&mut self, _: &[u8]) -> Result<(), ()> {
        unreachable!()
    }
}

#[derive(Default)]
struct Sleeps(usize);

impl Delay for Sleeps {
    fn sleep_us(&mut self, _: u32, _: u32) {
        self.0 += 1;
    }
}

#[test]
fn keeps_words_aligned_and_waits_after_busy_response() {
    let mut bus = Bus {
        acknowledge: true,
        ..Bus::default()
    };
    let mut delay = Sleeps::default();
    assert_eq!(
        Mailbox::send(&mut bus, &mut delay, &[0; 255]),
        Err(DspError::Rejected(-2))
    );
    assert_eq!(bus.chunks, [252, 3]);
    assert_eq!(delay.0, 1);
}

#[test]
fn times_out_without_reading_response_when_dsp_does_not_acknowledge() {
    let mut bus = Bus::default();
    let mut delay = Sleeps::default();
    assert_eq!(
        Mailbox::send(&mut bus, &mut delay, &[0; 3]),
        Err(DspError::AcknowledgeTimeout)
    );
    assert_eq!(bus.response_reads, 0);
    assert_eq!(delay.0, 200);
}
