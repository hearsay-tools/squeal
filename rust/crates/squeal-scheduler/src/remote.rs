use super::{Placement, Scheduler, Work};
use std::fmt;

/// The refusal is not a completed run. The caller retains owed work only for a lease wait.
#[derive(Debug)]
pub struct RemoteUnbound(String);

impl RemoteUnbound {
    pub fn new(why: &str, waits: bool, owed: bool) -> Self {
        let after = match (waits, owed) {
            (false, _) => "",
            (true, false) => "; nothing runs until a lease is claimed",
            (true, true) => "; the request runs once a lease is claimed",
        };
        Self(format!("remote {why}{after}"))
    }
}
impl fmt::Display for RemoteUnbound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for RemoteUnbound {}

/// One leaf of a stored not-run reason. Unbound work needs a lease, not a reconnect.
pub fn heals_on_recovery(kind: &str, state: Option<&str>) -> bool {
    match kind {
        "remote-unreachable" | "remote-lost" | "remote-refused" | "pool-full" => true,
        "not-planned" => matches!(state, Some("unreachable" | "refused")),
        _ => false,
    }
}

impl Scheduler {
    /// A dormant lane shuts every runner. Existing flights still drain and cancel.
    pub fn remote_dormant(&mut self, dormant: bool) {
        self.dormant = dormant;
    }

    /// Sample the current binding just before admission, never rewrite a flight's grant.
    /// Says whether a file moved.
    pub fn refresh_routes(
        &mut self,
        mut route: impl FnMut(&Work) -> (Placement, Placement),
    ) -> bool {
        let mut moved = false;
        for entry in self
            .files
            .values_mut()
            .filter(|e| e.phase == super::Phase::Queued)
        {
            let mut to = route(&entry.work);
            if entry.work.here {
                to = (Placement::Local, Placement::Local);
            }
            moved |= to != (entry.work.placement, entry.work.promoted_placement);
            (entry.work.placement, entry.work.promoted_placement) = to;
        }
        moved
    }
}
