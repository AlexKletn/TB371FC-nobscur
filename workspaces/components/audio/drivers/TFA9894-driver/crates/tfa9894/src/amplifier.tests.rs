use super::*;

struct Bus(Result<u16, u8>);

impl RegisterBus for Bus {
    type Error = u8;

    fn read(&mut self, register: u8) -> Result<u16, u8> {
        assert_eq!(register, 0x03);
        self.0
    }

    fn write(&mut self, _: u8, _: u16) -> Result<(), u8> {
        panic!("identification must not write registers");
    }
}

#[test]
fn preserves_the_silicon_revision() {
    let amplifier = Tfa9894::probe(Bus(Ok(0x1b94))).unwrap();
    assert_eq!(amplifier.revision().raw(), 0x1b94);
    assert_eq!(amplifier.revision().silicon_revision(), 0x1b);
}

#[test]
fn distinguishes_bus_error_from_wrong_chip() {
    assert!(matches!(
        Tfa9894::probe(Bus(Err(7))),
        Err(ProbeError::Bus(7))
    ));
    assert!(matches!(
        Tfa9894::probe(Bus(Ok(0x1b97))),
        Err(ProbeError::UnsupportedRevision(0x1b97))
    ));
}
