//! Age and keep decisions for a prune (026 D12.5/D15.8). Do not probe a foreign root
//! for daemon liveness, or turn a busy or unreadable local daemon into evidence of absence.
pub use crate::lease::Liveness;
use crate::{
    lease::{KeepCap, LeaseClock, Why, evictions, group_of, held_by, lease_expired},
    provider::{MachineRecord, MachineStatus, probe_root},
    settings::RemoteSettings,
};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Detached,
    Crashed,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PruneCause {
    WorktreeRemoved,
    Unused {
        idle_ms: f64,
        how: How,
    },
    Unfinished,
    Evicted {
        why: Why,
        idle_ms: f64,
        gone: bool,
        cap: KeepCap,
    },
    SlotExpired,
}
#[derive(Clone, Copy)]
pub struct UnusedContext<'a> {
    pub settings: &'a RemoteSettings,
    pub clock: LeaseClock<'a>,
    pub automatic: bool,
}
impl UnusedContext<'_> {
    pub(crate) fn in_scope(self, m: &MachineRecord) -> bool {
        !self.automatic || m.scope.as_ref().is_none_or(|s| s == self.clock.here)
    }
    fn own(self, m: &MachineRecord) -> bool {
        m.scope.as_ref().is_some_and(|s| s == self.clock.here)
            || (self.automatic && m.scope.is_none())
    }
    fn daemon(self, m: &MachineRecord) -> Liveness {
        if self.own(m) {
            probe_root(&m.worktree_root, self.clock.daemon_live)
        } else {
            Liveness::Absent
        }
    }
}
const UNKNOWN: &str = "its worktree's daemon could not be read";
pub fn detached_since(m: &MachineRecord) -> f64 {
    m.detached_at.unwrap_or(m.last_used_at)
}
/// `Err` is a keep reason to report. `Ok(None)` means no action and no report.
pub fn unused_cause(
    m: &MachineRecord,
    ctx: UnusedContext<'_>,
) -> Result<Option<PruneCause>, &'static str> {
    let Some(pool) = ctx.settings.machine_lane_of(m) else {
        return Ok(None);
    };
    let hours = pool.lane.keep_hours;
    if hours <= 0. {
        return Ok(None);
    }
    let (since, how) = match m.status {
        MachineStatus::Detached => (detached_since(m), How::Detached),
        MachineStatus::Awake | MachineStatus::Sleeping if ctx.own(m) => {
            (m.last_used_at, How::Crashed)
        }
        _ => return Ok(None),
    };
    let idle_ms = ctx.clock.now as f64 - since;
    if idle_ms < hours * 3_600_000. {
        return Ok(None);
    }
    match ctx.daemon(m) {
        Liveness::Alive => Ok(None),
        Liveness::Unknown => Err(UNKNOWN),
        Liveness::Absent => Ok(Some(PruneCause::Unused { idle_ms, how })),
    }
}
pub(crate) fn used_again(read: &MachineRecord, now: &MachineRecord) -> bool {
    read.status != now.status
        || read.last_used_at != now.last_used_at
        || read.detached_at != now.detached_at
}
pub fn still_unused(
    read: &MachineRecord,
    now: &MachineRecord,
    ctx: UnusedContext<'_>,
) -> Result<(), &'static str> {
    if used_again(read, now) {
        return Err("it was used again");
    }
    match ctx.daemon(now) {
        Liveness::Alive => Err("a daemon of its worktree is live"),
        Liveness::Unknown => Err(UNKNOWN),
        Liveness::Absent => Ok(()),
    }
}
#[derive(Default)]
pub struct Shared {
    pub expired: Vec<MachineRecord>,
    pub evicted: Vec<(MachineRecord, PruneCause)>,
}
/// Input is the prune's in-scope, shareable, non-deleting machines only.
pub fn shareable_causes(rows: &[MachineRecord], ctx: UnusedContext<'_>) -> Shared {
    let mut result = Shared::default();
    let mut seen = HashSet::new();
    for m in rows {
        if m.lease
            .as_ref()
            .is_some_and(|l| lease_expired(l, ctx.clock))
        {
            result.expired.push(m.clone());
        }
    }
    for m in rows {
        let group = group_of(m);
        if seen.contains(&group) || held_by(m, ctx.clock).is_some() {
            continue;
        }
        seen.insert(group);
        let Some(pool) = ctx.settings.machine_lane_of(m) else {
            continue;
        };
        let cap = KeepCap {
            keep: pool.lane.keep,
            keep_hours: pool.lane.keep_hours,
        };
        for e in evictions(rows, group, cap, ctx.clock) {
            result.evicted.push((
                e.record.clone(),
                PruneCause::Evicted {
                    why: e.why,
                    idle_ms: e.idle_ms,
                    gone: e.gone,
                    cap,
                },
            ));
        }
    }
    result
}
pub fn duration_text(ms: f64) -> String {
    let minutes = (ms.max(0.) / 60_000.) as i64;
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {} min", minutes / 60, minutes % 60)
    }
}
pub fn cause_text(cause: PruneCause, root: &str) -> String {
    let last = |gone| format!("of {}worktree {root}", if gone { "removed " } else { "" });
    let of = last(false);
    match cause {
        PruneCause::WorktreeRemoved => last(true),
        PruneCause::SlotExpired => format!("{of}, whose lease expired"),
        PruneCause::Unfinished => format!("{of}, whose delete was not finished"),
        PruneCause::Evicted {
            why: Why::Age,
            idle_ms,
            gone,
            cap,
        } => format!(
            "{}, unleased for {} (keepHours {})",
            last(gone),
            duration_text(idle_ms),
            squeal_json::number(cap.keep_hours)
        ),
        PruneCause::Evicted {
            why: Why::Keep,
            gone,
            cap,
            ..
        } => format!(
            "{}, unleased, over keep {} for its repository and template",
            last(gone),
            cap.keep
        ),
        PruneCause::Unused {
            idle_ms,
            how: How::Detached,
        } => format!("{of}, no daemon for {}", duration_text(idle_ms)),
        PruneCause::Unused {
            idle_ms,
            how: How::Crashed,
        } => format!(
            "{of}, no live daemon and unused for {}",
            duration_text(idle_ms)
        ),
    }
}
