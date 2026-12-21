//! Marks between the file layer (032-360, TypeScript's JSON counts) and the
//! policy (032-359, `usize`): a foreign mark is clamped before anything sums
//! it, and duplicate ids are merged into one demand.

use squeal_json::JsString;
use squeal_presence::host::pool::{PoolMark, ProjectCap};
use squeal_scheduler::capacity::host::{Mark, Project};

/// The policy's own mark as the file states it.
pub(super) fn to_file(mark: &Mark) -> PoolMark {
    PoolMark {
        id: JsString::from(mark.id.as_str()),
        want: mark.want as u64,
        grant: mark.grant as u64,
        since: mark.since.map(|s| s as f64),
        project: mark.project.as_ref().map(|p| ProjectCap {
            id: JsString::from(p.id.as_str()),
            slots: p.slots as u64,
        }),
        slow: mark.slow,
        least: (mark.least > 1).then_some(mark.least as u64),
        cores: mark.cores,
        background: mark.background.map(|b| b as u64),
        exec: None,
    }
}

/// The other holders a look counts: the fresh `foreign` marks read from disk
/// and the `siblings`' in-memory marks (roots this process serves in the
/// same directory). Every count is first clamped to `usize::MAX / (n + 2)`,
/// `n` the number of marks, so no sum the policy makes of them, with its
/// own lease beside, can overflow, merged duplicates included. A fractional
/// `since` is floored. Exec and runner-host marks count as any other.
pub(super) fn others(foreign: &[PoolMark], siblings: &[Mark]) -> Vec<Mark> {
    let cap = usize::MAX / (foreign.len() + siblings.len() + 2);
    let count = |v: u64| usize::try_from(v).unwrap_or(usize::MAX).min(cap);
    let mut out: Vec<Mark> = Vec::new();
    let from_disk = foreign.iter().map(|f| Mark {
        id: f.id.to_string_lossy().into_owned(),
        want: count(f.want),
        grant: count(f.grant),
        since: f.since.map(since_ms),
        slow: f.slow,
        least: f.least.map_or(1, count).max(1),
        project: f.project.as_ref().map(|p| Project {
            id: p.id.to_string_lossy().into_owned(),
            slots: count(p.slots),
        }),
        cores: f.cores.map(|c| c.min(cap as f64)),
        background: f.background.map(count),
    });
    let in_memory = siblings.iter().map(|s| {
        let mut m = s.clone();
        m.want = m.want.min(cap);
        m.grant = m.grant.min(cap);
        m.least = m.least.clamp(1, cap);
        m.background = m.background.map(|b| b.min(cap));
        m.cores = m.cores.map(|c| c.min(cap as f64));
        if let Some(p) = &mut m.project {
            p.slots = p.slots.min(cap);
        }
        m
    });
    for mark in from_disk.chain(in_memory) {
        match out.iter_mut().find(|o| o.id == mark.id) {
            Some(seen) => merge(seen, mark),
            None => out.push(mark),
        }
    }
    out
}

/// A JavaScript `since` in whole wall-clock ms: floored, saturating.
fn since_ms(since: f64) -> i64 {
    // `as` saturates at the ends and maps NaN to 0.
    since.floor() as i64
}

/// Two marks of one id count as one holder with both its grants: the
/// policy's CPU gate and grant totals see what TypeScript's sums see.
fn merge(seen: &mut Mark, mark: Mark) {
    let background = |m: &Mark| m.background.unwrap_or(m.grant);
    let cores = |m: &Mark| m.cores.unwrap_or(m.grant as f64);
    seen.background = (seen.background.is_some() || mark.background.is_some())
        .then(|| background(seen) + background(&mark));
    seen.cores = (seen.cores.is_some() || mark.cores.is_some()).then(|| cores(seen) + cores(&mark));
    seen.want += mark.want;
    seen.grant += mark.grant;
    // The older wait; a fast waiter in either makes the merged one fast.
    seen.slow = match (seen.since, mark.since) {
        (Some(_), Some(_)) => seen.slow && mark.slow,
        (None, Some(_)) => mark.slow,
        _ => seen.slow,
    };
    seen.since = match (seen.since, mark.since) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    seen.least = seen.least.max(mark.least);
    if seen.project.is_none() {
        seen.project = mark.project;
    }
}
