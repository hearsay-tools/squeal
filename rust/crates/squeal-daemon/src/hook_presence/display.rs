use super::Decision;
use crate::context::Presence;
use squeal_presence::{DaemonView, Down, MarkedStart, StartMark};
use std::io;

/// A confirmed outcome for this root. An ambiguous exchange is an error,
/// not `Unavailable`. Use the live owner's own Presence on a fresh heartbeat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ensure {
    Skipped,
    Spawned,
    Unavailable,
}

impl Decision {
    /// Registration before ensure. The Spawn-shaped *header* is 105's input
    /// for the told-start grace slot, never evidence to use in a later poll.
    pub fn seed(self, at: i64, down: Down) -> io::Result<Presence> {
        let mut presence = self.after(at, Ensure::Skipped, down, None)?;
        if self == Self::Open
            && let DaemonView::Down(d) = &mut presence.header
        {
            starting(d, at);
        }
        Ok(presence)
    }

    /// Tool/Stop registration or display. Supply the owner's independent
    /// down finding, and a separate, later down read only for a paid edit.
    /// No heartbeat, death or failed launch is inferred from a missing peer.
    pub fn after(
        self,
        at: i64,
        ensured: Ensure,
        mut down: Down,
        paid_edit: Option<Down>,
    ) -> io::Result<Presence> {
        if !(0..=squeal_json::MAX_SAFE_INTEGER).contains(&at) || self == Self::Fresh {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut edit = None;
        if let Self::Stopped { until_start } = self {
            if ensured != Ensure::Skipped {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            down = Down {
                since: down.since,
                stopped: true,
                until_start,
                ..Down::default()
            };
        } else if down.stopped || down.until_start {
            // Lost the preflight race. The caller must not reuse this decision.
            return Err(io::ErrorKind::InvalidInput.into());
        } else if ensured == Ensure::Spawned {
            starting(&mut down, at);
        } else if ensured == Ensure::Unavailable && down.starting.is_none() {
            edit = paid_edit.filter(|d| !d.stopped && !d.until_start && d.starting.is_none());
        }
        let mut presence = Presence::down(down);
        presence.edit_down = edit;
        Ok(presence)
    }
}

fn starting(down: &mut Down, at: i64) {
    if down.starting.is_some_and(|s| s.mark == StartMark::Start)
        || down.since.is_some_and(|beat| beat >= at)
    {
        return;
    }
    down.heartbeat_late = None;
    down.starting = Some(MarkedStart {
        since: at as f64,
        mark: StartMark::Spawn,
    });
}
