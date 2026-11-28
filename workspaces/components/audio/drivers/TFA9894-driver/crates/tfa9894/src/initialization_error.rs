use crate::Revision;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InitializationError<BusError> {
    UnsupportedRevision(Revision),
    RegisterAccess { register: u8, source: BusError },
}
