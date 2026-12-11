//! Whether a daemon validates the worktree (`daemonLiveness` in
//! `src/core/presence/heartbeat.ts`): its heartbeat is no older than two of its intervals.

use super::{DaemonRecord, WorktreeRecord};

/// A heartbeat is fresh within this many intervals.
pub const HEARTBEAT_GRACE_INTERVALS: i64 = 2;

/// A daemon alive with its last heartbeat, or down since its last one (`None`: never seen).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DaemonLiveness {
    Alive { last_heartbeat_at: i64 },
    Down { since: Option<i64> },
}

impl DaemonLiveness {
    pub fn is_alive(&self) -> bool {
        matches!(self, DaemonLiveness::Alive { .. })
    }
}

/// The liveness of `record` at `now` (epoch milliseconds, a JavaScript number, so the age is
/// computed in doubles as TypeScript computes it).
pub fn daemon_liveness(
    record: Option<&DaemonRecord>,
    now: f64,
    last_heartbeat_at: Option<i64>,
) -> DaemonLiveness {
    let Some(record) = record else {
        return DaemonLiveness::Down {
            since: last_heartbeat_at,
        };
    };
    let age = now - record.heartbeat_at as f64;
    if age <= (HEARTBEAT_GRACE_INTERVALS * record.heartbeat_interval_ms) as f64 {
        DaemonLiveness::Alive {
            last_heartbeat_at: record.heartbeat_at,
        }
    } else {
        DaemonLiveness::Down {
            since: Some(record.heartbeat_at),
        }
    }
}

/// `worktreeLiveness`: the worktree row's daemon, or its last heartbeat when none is recorded.
pub fn worktree_liveness(worktree: Option<&WorktreeRecord>, now: f64) -> DaemonLiveness {
    daemon_liveness(
        worktree.and_then(|w| w.daemon.as_ref()),
        now,
        worktree.and_then(|w| w.last_heartbeat_at),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn daemon(heartbeat_at: i64) -> DaemonRecord {
        DaemonRecord {
            socket_path: "/run/s.sock".into(),
            started_at: 0,
            heartbeat_at,
            heartbeat_interval_ms: 5_000,
            squeal_version: "0.0.0".into(),
        }
    }

    #[test]
    fn alive_within_two_intervals_down_after() {
        let d = daemon(100_000);
        assert!(daemon_liveness(Some(&d), 110_000.0, None).is_alive());
        assert_eq!(
            daemon_liveness(Some(&d), 110_001.0, None),
            DaemonLiveness::Down {
                since: Some(100_000)
            }
        );
        assert_eq!(
            daemon_liveness(None, 0.0, Some(7)),
            DaemonLiveness::Down { since: Some(7) }
        );
    }
}
