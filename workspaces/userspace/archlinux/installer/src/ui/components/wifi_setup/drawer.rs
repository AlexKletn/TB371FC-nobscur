use std::time::{Duration, Instant};

pub(super) const MOUNT_DELAY: Duration = Duration::from_millis(24);
pub(super) const DISMISS_DELAY: Duration = Duration::from_millis(220);

#[derive(Clone, Copy, Default)]
pub(super) enum Drawer {
    #[default]
    Hidden,
    Mounting(Instant),
    Open,
    Closing(Instant),
}

impl Drawer {
    pub(super) fn advance(self, now: Instant) -> Self {
        match self {
            Self::Mounting(deadline) if now >= deadline => Self::Open,
            Self::Closing(deadline) if now >= deadline => Self::Hidden,
            state => state,
        }
    }
}
