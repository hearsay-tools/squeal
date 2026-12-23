//! The CPU gate and the background ceiling (TS `cores.ts`, `background.ts`
//! and `pool.ts` helpers, 0.1.812).

use super::{Lane, Mark, Refusal};

/// `capacity.backgroundShare`'s default (021 D18).
pub const DEFAULT_BACKGROUND_SHARE: f64 = 0.75;

/// A number from 0 to 1.
pub fn is_background_share(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

/// The busy CPUs below which a background tier takes a permit: `share` of `cpus`, to 0.01.
pub fn background_ceiling(share: f64, cpus: usize) -> f64 {
    (share * cpus as f64 * 100.0).round() / 100.0
}

/// The workers a backlog tier's fair shares divide: the ceiling rounded up,
/// raised to `least`, at most `host_slots` and at least 1 (row 011-424).
pub fn backlog_share_slots(ceiling: f64, host_slots: usize, least: usize) -> usize {
    let ceiling = ceiling.ceil().max(0.0) as usize;
    host_slots.min(ceiling.max(least)).max(1)
}

/// The permits a mark's background tiers hold; an older mark's whole grant.
pub fn background_of(mark: &Mark) -> usize {
    mark.background.unwrap_or(mark.grant)
}

/// The cores counted in use before a permit is taken: the marks' (a mark
/// without cores counts its grant) plus `own`, or `busy` when more. Summed
/// from `own` in the marks' order, as TS does.
pub fn gated_cores(marks: &[Mark], own: f64, busy: Option<f64>) -> f64 {
    let marked = marks
        .iter()
        .fold(own, |sum, m| sum + m.cores.unwrap_or(m.grant as f64));
    marked.max(busy.unwrap_or(0.0))
}

/// A background tier's gate: the host's busy cores when read, and the ceiling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Background {
    pub busy: Option<f64>,
    pub ceiling: f64,
}

/// How many of `want` permits the CPU gate allows (011 C10 Size, 021 D18).
///
/// A checkpoint takes each permit while the cores are below the slots or the
/// grants below half of them. A background tier takes each while the cores
/// are below the ceiling alone.
pub fn gated_permits(
    marks: &[Mark],
    own_cores: f64,
    own_grant: usize,
    host_slots: usize,
    want: usize,
    background: Option<Background>,
) -> usize {
    let mut cores = gated_cores(marks, own_cores, background.and_then(|b| b.busy));
    let mut taken = 0;
    if let Some(b) = background {
        while taken < want && cores < b.ceiling {
            cores += 1.0;
            taken += 1;
        }
        return taken;
    }
    let mut grants = marks.iter().map(|m| m.grant).sum::<usize>() + own_grant;
    let half = host_slots as f64 / 2.0;
    while taken < want && (cores < host_slots as f64 || (grants as f64) < half) {
        cores += 1.0;
        grants += 1;
        taken += 1;
    }
    taken
}

/// Whether waiter `o` is served before a tier of `lane` waiting since `rank`:
/// a slow waiter before a younger slow tier only, a fast one before any slow
/// tier and a younger fast one.
pub fn served_before(o: &Mark, lane: Lane, rank: i64) -> bool {
    let Some(since) = o.since else {
        return false;
    };
    if o.slow {
        return lane == Lane::Slow && since < rank;
    }
    lane == Lane::Slow || since < rank
}

/// The cause of a look that got nothing: a share below the fewest workers,
/// else a gate below them, else the permits were not free (row 017-37).
pub fn refusal_of(gated: usize, fewest: usize, target: usize) -> Refusal {
    if target < fewest {
        Refusal::Share
    } else if gated < fewest {
        Refusal::Ceiling
    } else {
        Refusal::Queue
    }
}

/// The ceiling's refusals, one log line per episode (row 011-404).
#[derive(Debug, Default)]
pub(super) struct Episodes {
    open: Option<(i64, i64, usize)>,
}

const EPISODE_QUIET_MS: i64 = super::MARK_FRESH_MS;

impl Episodes {
    /// A refused look at `now`: the line at its episode's first look.
    pub fn refused(&mut self, now: i64, line: impl FnOnce() -> String) -> Option<String> {
        if let Some((_, last, looks)) = &mut self.open
            && now - *last < EPISODE_QUIET_MS
        {
            *last = now;
            *looks += 1;
            return None;
        }
        self.open = Some((now, now, 1));
        Some(line())
    }

    /// A backlog grant at `now`: an open episode ends with its length.
    pub fn granted(&mut self, now: i64) -> Option<String> {
        let (since, last, looks) = self.open.take()?;
        if now - last >= EPISODE_QUIET_MS {
            return None;
        }
        let seconds = ((now - since) as f64 / 1_000.0).round();
        let looks = if looks == 1 {
            "1 refused look".to_owned()
        } else {
            format!("{looks} refused looks")
        };
        Some(format!(
            "the background ceiling let a backlog tier start after {seconds} s and {looks}"
        ))
    }
}

/// `the background ceiling refused a backlog tier: 19.4 busy CPUs, ceiling 18 (0.75 of 24 CPUs)`.
pub fn ceiling_refusal_line(busy: f64, ceiling: f64, share: f64, cpus: usize) -> String {
    let round = |v: f64| (v * 10.0).round() / 10.0;
    format!(
        "the background ceiling refused a backlog tier: {} busy CPUs, ceiling {} ({share} of {cpus} CPUs)",
        round(busy),
        round(ceiling)
    )
}
