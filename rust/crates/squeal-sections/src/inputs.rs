//! Plain inputs other rows compute (spec 032 Wave 2b, shared rules): the daemon view of row
//! 032-12, the header of row 032-13, the policy of row 032-11. Row 032-08 fills them from the
//! real values.

/// The daemon's state as `statusView` gives it (`DaemonLiveness.state`); the sections read only
/// whether it is alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonState {
    Alive,
    /// Any other state (`late`, `starting`, `dead`, `none`, ...).
    NotAlive,
}

impl DaemonState {
    pub fn is_alive(self) -> bool {
        self == DaemonState::Alive
    }
}
