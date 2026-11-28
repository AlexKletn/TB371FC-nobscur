use super::*;

#[derive(Default)]
struct Bus {
    read_key: bool,
    writes: [(u8, u16); 17],
    writes_count: usize,
    fail_register: Option<u8>,
}

impl RegisterBus for Bus {
    type Error = u8;

    fn read(&mut self, register: u8) -> Result<u16, u8> {
        assert_eq!(register, 0xfb);
        assert_eq!(self.writes[0], (0x0f, 0x5a6b));
        self.read_key = true;
        Ok(0xabcd)
    }

    fn write(&mut self, register: u8, value: u16) -> Result<(), u8> {
        if self.fail_register == Some(register) {
            return Err(7);
        }
        if register == 0xa0 {
            assert!(self.read_key);
        }
        self.writes[self.writes_count] = (register, value);
        self.writes_count += 1;
        Ok(())
    }
}

#[test]
fn derives_second_key_and_programs_n1a1_defaults_in_order() {
    let mut bus = Bus::default();
    initialize(&mut bus, Revision::decode(N1A1).unwrap()).unwrap();
    assert_eq!(bus.writes_count, 17);
    assert_eq!(bus.writes[1], (0xa0, 0xab97));
    assert_eq!(&bus.writes[2..], N1A1_DEFAULTS);
}

#[test]
fn aborts_on_register_failure_and_returns_its_address() {
    let mut bus = Bus {
        fail_register: Some(0x01),
        ..Bus::default()
    };
    assert_eq!(
        initialize(&mut bus, Revision::decode(N1A1).unwrap()),
        Err(InitializationError::RegisterAccess {
            register: 0x01,
            source: 7
        })
    );
    assert_eq!(bus.writes_count, 3);
}

#[test]
fn leaves_unverified_revisions_untouched() {
    let mut bus = Bus::default();
    let revision = Revision::decode(0x1b94).unwrap();
    assert_eq!(
        initialize(&mut bus, revision),
        Err(InitializationError::UnsupportedRevision(revision))
    );
    assert_eq!(bus.writes_count, 0);
}
