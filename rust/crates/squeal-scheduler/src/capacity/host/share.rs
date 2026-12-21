//! Fair shares of the host's slots (TS `src/core/capacity/share.ts`, 0.1.812).

use super::Project;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// One daemon with backlog work, as its mark (or the caller itself) states it.
#[derive(Clone, Debug, PartialEq)]
pub struct Demand {
    pub id: String,
    /// The workers its backlog tiers want; a share counts at least 1.
    pub want: usize,
    /// Since when it has had less than its share, wall-clock ms; `None` while served.
    pub since: Option<i64>,
    /// It waits for slow-lane tiers only: every fast-lane waiter goes first.
    pub slow: bool,
    /// The fewest workers its waiting tier runs with; 1 when the mark omits it.
    pub least: usize,
    pub project: Option<Project>,
}

/// Each daemon's fair share of `host_slots`, by id (TS `fairShares`).
///
/// Max-min fairness in seniority order, a capped project's members first
/// share its slots, and a share below its `least` is raised from the most
/// junior shares when they hold enough.
pub fn fair_shares(host_slots: usize, demands: &[Demand]) -> BTreeMap<String, usize> {
    let mut senior: Vec<&Demand> = demands.iter().collect();
    senior.sort_by(|a, b| by_seniority(a, b));
    let mut capped = BTreeMap::new();
    let mut projects: Vec<(String, usize, Vec<&Demand>)> = Vec::new();
    for demand in &senior {
        capped.insert(demand.id.clone(), demand.want.max(1));
        let Some(project) = &demand.project else {
            continue;
        };
        match projects.iter_mut().find(|(id, ..)| *id == project.id) {
            Some((_, slots, members)) => {
                *slots = (*slots).min(project.slots);
                members.push(demand);
            }
            None => projects.push((project.id.clone(), project.slots, vec![demand])),
        }
    }
    for (_, slots, members) in &projects {
        let entries: Vec<(&str, usize)> = members
            .iter()
            .map(|m| (m.id.as_str(), capped.get(&m.id).copied().unwrap_or(1)))
            .collect();
        for (id, share) in water_fill(*slots, &entries) {
            capped.insert(id, share);
        }
    }
    let entries: Vec<(&str, usize)> = senior
        .iter()
        .map(|d| (d.id.as_str(), capped.get(&d.id).copied().unwrap_or(1)))
        .collect();
    let mut shares = water_fill(host_slots, &entries);
    raise_to_least(&senior, &mut shares, &capped);
    shares
}

/// A share below its tier's `least` is raised to it from the most junior
/// shares; where those hold too little it stays and the tier waits.
fn raise_to_least(
    senior: &[&Demand],
    shares: &mut BTreeMap<String, usize>,
    capped: &BTreeMap<String, usize>,
) {
    for (i, demand) in senior.iter().enumerate() {
        let share = shares.get(&demand.id).copied().unwrap_or(0);
        let least = demand
            .least
            .min(capped.get(&demand.id).copied().unwrap_or(1));
        if share == 0 || share >= least {
            continue;
        }
        let juniors: Vec<&Demand> = senior[i + 1..].iter().rev().copied().collect();
        let held: usize = juniors
            .iter()
            .map(|j| shares.get(&j.id).copied().unwrap_or(0))
            .sum();
        if held < least - share {
            continue;
        }
        let mut short = least - share;
        for junior in juniors {
            let theirs = shares.get(&junior.id).copied().unwrap_or(0);
            let taken = short.min(theirs);
            shares.insert(junior.id.clone(), theirs - taken);
            short -= taken;
        }
        shares.insert(demand.id.clone(), least);
    }
}

/// Fast-lane waiters before slow-lane ones, the longest waiter first; a
/// daemon that has its share after every waiter; then by id.
fn by_seniority(a: &Demand, b: &Demand) -> Ordering {
    let slow = |d: &Demand| d.since.is_some() && d.slow;
    if a.since.is_some() && b.since.is_some() && slow(a) != slow(b) {
        return slow(a).cmp(&slow(b));
    }
    match (a.since, b.since) {
        (Some(x), Some(y)) if x != y => return x.cmp(&y),
        (Some(_), None) => return Ordering::Less,
        (None, Some(_)) => return Ordering::Greater,
        _ => {}
    }
    a.id.cmp(&b.id)
}

/// Max-min fair division of `total` in the entries' order: those wanting no
/// more than an equal share get their want, the rest share what is left, the
/// remainder one each to the first of them.
fn water_fill(total: usize, entries: &[(&str, usize)]) -> BTreeMap<String, usize> {
    let mut shares = BTreeMap::new();
    let mut left = total;
    let mut pending: Vec<(&str, usize)> = entries.to_vec();
    while !pending.is_empty() {
        let level = left / pending.len();
        let small: Vec<(&str, usize)> = pending.iter().copied().filter(|e| e.1 <= level).collect();
        if small.is_empty() {
            let mut extra = left - level * pending.len();
            for (id, _) in &pending {
                shares.insert((*id).to_owned(), level + usize::from(extra > 0));
                extra = extra.saturating_sub(1);
            }
            break;
        }
        for (id, want) in small {
            shares.insert(id.to_owned(), want);
            left -= want;
        }
        pending.retain(|e| e.1 > level);
    }
    shares
}
