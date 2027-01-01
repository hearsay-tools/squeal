use super::*;
use plan::Candidate;

fn estimate(sum: f64, longest: f64, width: usize) -> f64 {
    sum / width as f64 + (1.0 - 1.0 / width as f64) * longest
}

/// The reported estimate uses the first file's runner width, unlike the
/// conservative wall used for selection (tier-width.ts).
pub(super) fn estimate_ms(files: &[&Entry], workers: usize) -> f64 {
    let times = files.iter().map(|e| e.work.duration_ms.unwrap_or(0) as f64);
    let width = files[0].work.width(workers).min(files.len());
    estimate(times.clone().sum(), times.fold(0.0, f64::max), width)
}

/// One round of the workers always fits. A tier holds files of one part, so
/// its wall is one list-scheduling bound, at the narrowest worker width.
/// A file without a last time counts as `unknown`.
fn fit(files: &[&Entry], workers: usize, budget: f64, unknown: u64) -> usize {
    let (mut sum, mut longest, mut narrow) = (0.0, 0.0_f64, usize::MAX);
    for (i, entry) in files.iter().enumerate() {
        let time = entry.work.duration_ms.unwrap_or(unknown) as f64;
        sum += time;
        longest = longest.max(time);
        narrow = narrow.min(entry.work.width(workers));
        if i >= narrow && estimate(sum, longest, narrow) > budget {
            return i;
        }
    }
    files.len()
}

/// The host policy of a tier picked from `files` (TS `poolKind`). A fast
/// tier is the checkpoint's only when its head was requested: fitting
/// always keeps the head, so the claim matches the files that run, never an
/// unselected tail. A requested file behind the head counts as backlog
/// (gated, never a bypass). Group lane and exemption are set in `groups.rs`.
pub(super) fn pool_of(kind: Kind, files: &[&Entry]) -> PoolAsk {
    let mut pool = PoolAsk::of(kind);
    if matches!(kind, Kind::Turn | Kind::Backlog) && files.first().is_some_and(|e| e.requested) {
        pool.kind = capacity::host::Kind::Checkpoint;
    }
    pool
}

fn width(files: &[&Entry], workers: usize) -> usize {
    files
        .iter()
        .map(|e| e.work.width(workers))
        .max()
        .unwrap_or(1)
        .min(files.len())
}

/// How many files may share a run without a grant where `waiting` files like
/// `head` wait. Four files on three processes take two rounds, so if one run
/// does not hold them all, it takes as many as its processes end together. Else
/// they stay together: a run of its own for the last file costs more than the
/// second round (032-1383).
pub(super) fn ungranted(head: &Entry, waiting: usize, tier_size: usize) -> usize {
    match head.work.own_workers {
        Some(own) if waiting > tier_size && own <= tier_size => tier_size - tier_size % own,
        _ => tier_size,
    }
}

/// A named batch follows edit routing. Test the first local file against
/// both walls (tier-pick.ts): only switch to local sizing if it joins the
/// remote prefix and the whole prefix including it fits here too.
fn batch(
    files: &mut Vec<&Entry>,
    ask: Ask,
    tier_size: usize,
    budget: f64,
    grant: &mut impl FnMut(Ask) -> Option<Grant>,
) -> Option<Allocation> {
    let route = files[0].work.promoted_placement;
    let local = files
        .iter()
        .position(|e| e.work.promoted_placement == Placement::Local)
        .unwrap_or(files.len());
    if let Placement::Remote(remote) = route {
        if remote == Some(0) {
            return None;
        }
        let prefix = &files[..(local + 1).min(files.len())];
        let keep = fit(prefix, remote.unwrap_or(1), budget, 0);
        if keep <= local {
            files.truncate(keep);
            return Some(Allocation::Remote(remote));
        }
    }

    // The local offer is a query only. A failed replay leases nothing. A
    // host that has not answered yet is no refusal: start nothing, retry.
    let offered = grant(ask);
    if offered.is_some_and(|g| g.wait) {
        return None;
    }
    let workers = offered.map_or(0, |g| g.workers.min(ask.want));
    let least = offered.and_then(|g| g.least).unwrap_or(ask.least);
    let keep = fit(files, workers, budget, 0);
    if keep <= local
        && let Placement::Remote(remote) = route
    {
        files.truncate(local);
        return Some(Allocation::Remote(remote));
    }

    // Refused or narrower than an edit: re-pick without the wall or a lease.
    let edit = ungranted(files[0], files.len(), tier_size).min(files.len());
    if workers < least || width(&files[..keep], workers) < width(&files[..edit], edit) {
        files.truncate(edit);
        return Some(Allocation::Unleased);
    }
    files.truncate(keep);
    Some(Allocation::Local(workers.min(keep)))
}

/// How long a run of many may take by the last times of its files.
const MANY_MS: f64 = 1_000.0;

/// A run for an edit that very many tests import (032-907), as wide as a
/// background run. A result is told when its run ends, and a failure among them
/// must not come later than from runs of four. So a run has at most twice the
/// files of the one before, `last`, and fits `MANY_MS`: the last times alone
/// say too little, a file also costs its start. A file without a last time
/// counts as the longest that the runs before have `shown`; before the first of
/// them has ended, or when that alone is too long, it joins none. Where that is
/// no more than an edit's tier, it is one, and needs no permit. A runner with
/// slots opens one of them, up to as many as the background has: its hosts run
/// a few files each, and a longer run would only tell later. None: the pool has
/// not answered, or it has no permit and others of them run (`beside`).
pub(super) fn one_of_many(
    queue: &[&Entry],
    policy: Policy,
    last: usize,
    shown: &BTreeMap<Lane, u64>,
    beside: bool,
    grant: &mut impl FnMut(Ask) -> Option<Grant>,
) -> Option<Candidate> {
    let first = &queue[0].work;
    if first.slot.is_some() {
        if first.placement == Placement::Local {
            let many: Vec<_> = queue.iter().copied().filter(|e| e.work.many).collect();
            let files = plan::pick(&many, Kind::Backlog, policy.backlog_size);
            let offer = grant(Ask {
                lane: first.lane,
                kind: Kind::Backlog,
                want: 1,
                least: 1,
                pool: PoolAsk::of(Kind::Backlog),
            });
            if offer.is_some_and(|g| g.wait) {
                return None;
            }
            if offer.is_some_and(|g| g.workers > 0) {
                let allocation = Allocation::Local(1);
                return Some(Candidate::new(&files, Kind::Backlog, allocation));
            }
        }
        if beside {
            return None;
        }
        let files = plan::pick(queue, Kind::Edit, policy.tier_size);
        return Some(Candidate::new(&files, Kind::Edit, Allocation::Unleased));
    }
    let size = 2 * last.max(policy.tier_size);
    // As in an edit's tier, a quick file waits for no slow one.
    let mut files = plan::pick(queue, Kind::Turn, size.min(policy.backlog_size));
    let shown = shown.get(&queue[0].work.lane).copied();
    let shown = shown.unwrap_or(u64::MAX);
    let quick = shown as f64 <= MANY_MS;
    files.retain(|e| e.work.many && (quick || e.work.duration_ms.is_some()));
    if let Some(first) = files.first().map(|e| &e.work)
        && first.placement == Placement::Local
    {
        let ask = Ask {
            lane: first.lane,
            kind: Kind::Backlog,
            want: width(&files, files.len()),
            least: width(&files, 1),
            pool: PoolAsk::of(Kind::Backlog),
        };
        let offer = grant(ask);
        if offer.is_some_and(|g| g.wait) {
            return None;
        }
        let workers = offer.map_or(0, |g| g.workers.min(ask.want));
        let least = offer.and_then(|g| g.least).unwrap_or(ask.least);
        let keep = fit(&files, workers, MANY_MS, shown);
        if workers >= least && keep > policy.tier_size {
            files.truncate(keep);
            let allocation = Allocation::Local(workers.min(keep));
            return Some(Candidate::new(&files, Kind::Backlog, allocation));
        }
    }
    let files = plan::pick(queue, Kind::Edit, policy.tier_size);
    Some(Candidate::new(&files, Kind::Edit, Allocation::Unleased))
}

pub(super) fn allocate(
    files: &mut Vec<&Entry>,
    kind: Kind,
    policy: Policy,
    grant: &mut impl FnMut(Ask) -> Option<Grant>,
) -> Option<Allocation> {
    let first = &files[0].work;
    if kind == Kind::Edit {
        return Some(Allocation::Unleased);
    }
    let slot = first.slot.is_some();
    let ask = Ask {
        lane: first.lane,
        kind,
        want: if slot { 1 } else { width(files, files.len()) },
        least: if slot { 1 } else { width(files, 1) },
        pool: pool_of(kind, files),
    };
    let half = policy
        .timeout_ms
        .map_or(f64::INFINITY, |ms| ms as f64 / 2.0);
    if kind == Kind::Batch {
        return batch(files, ask, policy.tier_size, half, grant);
    }
    let budget = half.min(120_000.0);
    if matches!(kind, Kind::Backlog | Kind::Turn)
        && let Placement::Remote(remote) = first.placement
        && files.iter().all(|e| e.work.placement == first.placement)
    {
        if remote == Some(0) {
            return None;
        }
        if kind == Kind::Backlog && !slot {
            let workers = remote.unwrap_or(policy.backlog_size);
            files.truncate(fit(files, workers, budget, 0));
        }
        return Some(Allocation::Remote(remote));
    }
    let g = grant(ask)?;
    // The hosted pool's agreed minimum (a runner floor at the permanent
    // cap, decision 19219) keeps the tier whole; otherwise the raw one.
    let least = g.least.unwrap_or(ask.least);
    // A whole-tier minimum above the permanent cap: the head alone at its
    // singleton width (`widthOver`), asked again as an ordinary ask.
    // Temporary shortage keeps the multi-file minimum.
    if matches!(kind, Kind::Backlog | Kind::Turn) && g.most.is_some_and(|most| most < least) {
        files.truncate(1);
        let one = width(files, 1);
        let single = Ask {
            want: one,
            least: one,
            ..ask
        };
        let g = grant(single).filter(|g| !g.wait && g.workers >= one)?;
        return Some(Allocation::Local(g.workers.min(one)));
    }
    if g.workers < least {
        return None;
    }
    let workers = g.workers.min(ask.want);
    if !slot && kind == Kind::Backlog {
        let share = g
            .full_width
            .map_or(1.0, |full| (workers as f64 / full.max(1) as f64).min(1.0));
        files.truncate(fit(files, workers, budget * share, 0));
    }
    Some(Allocation::Local(workers.min(files.len())))
}
