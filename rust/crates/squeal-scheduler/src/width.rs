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

fn width(files: &[&Entry], workers: usize) -> usize {
    files
        .iter()
        .map(|e| e.work.width(workers))
        .max()
        .unwrap_or(1)
        .min(files.len())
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
    };
    let timeout = policy.timeout_ms.map_or(f64::INFINITY, |ms| ms as f64);
    let budget = (timeout / 2.0).min(120_000.0);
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
    let g = grant(ask).filter(|g| g.workers >= ask.least);
    if kind == Kind::Batch {
        // A named wait never gets fewer workers than an unleased edit.
        let edit = policy.tier_size.min(files.len());
        if g.is_none_or(|g| width(files, g.workers) < width(&files[..edit], edit)) {
            files.truncate(edit);
            return Some(Allocation::Unleased);
        }
    }
    let g = g?;
    let workers = g.workers.min(ask.want);
    if !slot && matches!(kind, Kind::Backlog | Kind::Batch) {
        let share = g
            .full_width
            .map_or(1.0, |full| (workers as f64 / full.max(1) as f64).min(1.0));
        let wall = if kind == Kind::Batch {
            timeout
        } else {
            budget * share
        };
        files.truncate(fit(files, workers, wall));
    }
    Some(Allocation::Local(workers.min(files.len())))
}
