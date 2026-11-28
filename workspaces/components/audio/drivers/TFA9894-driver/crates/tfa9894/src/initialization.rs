use crate::{InitializationError, RegisterBus, Revision};

const N1A1: u16 = 0x1a94;
const N1A1_DEFAULTS: &[(u8, u16)] = &[
    (0x00, 0xa245),
    (0x01, 0x15da),
    (0x02, 0x5288),
    (0x52, 0xbe17),
    (0x53, 0x0dbe),
    (0x56, 0x05c3),
    (0x57, 0x0344),
    (0x61, 0x0032),
    (0x71, 0x00cf),
    (0x72, 0x34a9),
    (0x73, 0x38c8),
    (0x76, 0x0067),
    (0x80, 0x0000),
    (0x81, 0x5799),
    (0x82, 0x0104),
];

pub(crate) fn initialize<Bus: RegisterBus>(
    bus: &mut Bus,
    revision: Revision,
) -> Result<(), InitializationError<Bus::Error>> {
    const FIRST_KEY_REGISTER: u8 = 0x0f;
    const FIRST_KEY: u16 = 0x5a6b;
    const SECOND_KEY_SOURCE: u8 = 0xfb;
    const SECOND_KEY_REGISTER: u8 = 0xa0;
    const SECOND_KEY_XOR: u16 = 0x005a;

    if revision.raw() != N1A1 {
        return Err(InitializationError::UnsupportedRevision(revision));
    }

    write(bus, FIRST_KEY_REGISTER, FIRST_KEY)?;
    let key_source =
        bus.read(SECOND_KEY_SOURCE)
            .map_err(|source| InitializationError::RegisterAccess {
                register: SECOND_KEY_SOURCE,
                source,
            })?;
    write(bus, SECOND_KEY_REGISTER, key_source ^ SECOND_KEY_XOR)?;

    for &(register, value) in N1A1_DEFAULTS {
        write(bus, register, value)?;
    }
    Ok(())
}

fn write<Bus: RegisterBus>(
    bus: &mut Bus,
    register: u8,
    value: u16,
) -> Result<(), InitializationError<Bus::Error>> {
    bus.write(register, value)
        .map_err(|source| InitializationError::RegisterAccess { register, source })
}

#[cfg(test)]
#[path = "initialization.tests.rs"]
mod tests;
