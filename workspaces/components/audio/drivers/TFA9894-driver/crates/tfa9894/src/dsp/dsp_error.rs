use crate::container::ContainerError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DspError<BusError> {
    Bus(BusError),
    Container(ContainerError),
    IncompatiblePatch,
    InvalidMessageLength,
    AcknowledgeTimeout,
    ResponseTimeout,
    Rejected(i32),
}
