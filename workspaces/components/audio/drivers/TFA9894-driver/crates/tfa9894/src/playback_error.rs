use crate::dsp::DspError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaybackError<BusError> {
    Bus(BusError),
    Dsp(DspError<BusError>),
    InvalidSlot,
    ClockTimeout,
}
