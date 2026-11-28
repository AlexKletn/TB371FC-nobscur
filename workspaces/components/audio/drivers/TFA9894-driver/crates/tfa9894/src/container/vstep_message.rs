pub struct VstepMessage<'a> {
    pub kind: u8,
    pub bytes: &'a [u8],
}

impl VstepMessage<'_> {
    pub const fn cold_command(&self) -> Option<u8> {
        match self.kind {
            0 => Some(0),
            2 => Some(7),
            _ => None,
        }
    }
}
