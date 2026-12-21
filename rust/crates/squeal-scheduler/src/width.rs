use super::*;

fn estimate(sum: f64, longest: f64, width: usize) -> f64 {
    sum / width as f64 + (1.0 - 1.0 / width as f64) * longest
}

/// The reported estimate uses the first file's runner width, unlike the
/// conservative multi-part wall used for selection (tier-width.ts).
pub(super) fn estimate_ms(files: &[&Entry], workers: usize) -> f64 {
    let times = files.iter().map(|e| e.work.duration_ms.unwrap_or(0) as f64);
    let width = files[0].work.width(workers).min(files.len());
    estimate(times.clone().sum(), times.fold(0.0, f64::max), width)
}

#[derive(Default)]
struct Part {
    sum: f64,
    longest: f64,
    width: usize,
    estimate: f64,
}

/// One round of the first part always fits. Beyond that each sequential
/// part adds its own list-scheduling bound, at its narrowest worker width.
fn fit(files: &[&Entry], workers: usize, budget: f64) -> usize {
    let mut parts = BTreeMap::<u32, Part>::new();
    let mut total = 0.0;
    for (i, entry) in files.iter().enumerate() {
        let work = &entry.work;
        let first = work.part == files[0].work.part && parts.len() <= 1;
        let part = parts.entry(work.part).or_default();
        let time = work.duration_ms.unwrap_or(0) as f64;
        part.sum += time;
        part.longest = part.longest.max(time);
        let width = work.width(workers);
        part.width = if part.width == 0 {
            width
        } else {
            part.width.min(width)
        };
        total -= part.estimate;
        part.estimate = estimate(part.sum, part.longest, part.width);
        total += part.estimate;
        if !(first && i < part.width) && total > budget {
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
        let keep = fit(prefix, remote.unwrap_or(1), budget);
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
    let keep = fit(files, workers, budget);
    if keep <= local
        && let Placement::Remote(remote) = route
    {
        files.truncate(local);
        return Some(Allocation::Remote(remote));
    }

    // Refused or narrower than an edit: re-pick without the wall or a lease.
    let edit = tier_size.min(files.len());
    if workers < least || width(&files[..keep], workers) < width(&files[..edit], edit) {
        files.truncate(edit);
        return Some(Allocation::Unleased);
    }
    files.truncate(keep);
    Some(Allocation::Local(workers.min(keep)))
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
            files.truncate(fit(files, remote.unwrap_or(policy.backlog_size), budget));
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
        files.truncate(fit(files, workers, budget * share));
    }
    Some(Allocation::Local(workers.min(files.len())))
}
