//! Platform-independent vocabulary. These states do not imply platform protection.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum State {
    #[default]
    Disconnected,
    Preparing,
    EstablishingEntry,
    FetchingCandidates,
    TestingExits,
    Connected,
    Degraded,
    Recovering,
    Stopping,
    Failed,
}

/// Opaque identifier for an attempt. Late events from prior attempts are ignored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Generation(pub u64);
