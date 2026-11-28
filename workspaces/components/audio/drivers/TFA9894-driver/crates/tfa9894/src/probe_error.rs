#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProbeError<BusError> {
    Bus(BusError),
    UnsupportedRevision(u16),
}
