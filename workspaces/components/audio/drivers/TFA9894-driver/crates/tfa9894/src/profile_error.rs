use crate::container::ContainerError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileError<BusError> {
    Container(ContainerError),
    RegisterAccess { register: u8, source: BusError },
}
