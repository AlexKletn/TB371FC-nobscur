#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContainerError {
    InvalidHeader,
    InvalidDescriptor,
    Truncated,
    DeviceNotFound,
    ProfileNotFound,
    InvalidBitfield,
}
