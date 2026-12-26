//! 032-777. A new worktree has no times of its own. It orders and packs its
//! background by the last times of the clone's other worktrees.
use super::edit_first::{begun, edit, tiers};
use super::start_cut::{TESTS, repo, test};
use super::*;
use squeal_scheduler::Kind;
use std::collections::BTreeSet;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// `core`, `own` and `none` ran in no worktree.
const UNKNOWN: usize = 3;

/// A first start that runs everything, up to `size` files at once.
fn started(
    name: &str,
    size: usize,
    time: impl Fn(usize) -> u64 + Send + Sync + 'static,
) -> (Scratch, WorktreeEngine, Arc<AtomicUsize>) {
    let t = repo(name, true);
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}},"runner":{{"tierSize":2,"backlogTierSize":{size}}}}}"#
        ),
    );
    // Fewer workers than files, or a round of the workers holds them all.
    t.write(
        "vitest.config.mjs",
        "export default {test:{include:['**/*.test.mjs'],name:'v',maxWorkers:2}};",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    e.clone_times(move |files| {
        count.fetch_add(files.len(), Ordering::Relaxed);
        let time = |n| {
            let file = files.iter().find(|f| f.path == test(n))?;
            Some((file.clone(), time(n)))
        };
        Ok((0..TESTS).filter_map(time).collect())
    });
    (t, e, asked)
}

fn set(tests: impl IntoIterator<Item = usize>) -> BTreeSet<String> {
    tests.into_iter().map(test).collect()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_new_worktree_runs_first_what_was_quick_in_another() {
    let (_t, mut e, asked) = started("times-order", 6, |n| (TESTS - n) as u64 * 10);
    let tiers = tiers(&mut e);
    let ran: Vec<BTreeSet<_>> = tiers
        .iter()
        .map(|t| t.1.iter().cloned().collect())
        .collect();
    for (n, tier) in ran[..TESTS / 6].iter().enumerate() {
        let last = TESTS - 6 * n;
        assert_eq!(*tier, set(last - 6..last), "{tiers:?}");
    }
    assert_eq!(ran[TESTS / 6].len(), UNKNOWN, "{tiers:?}");
    // Once for each file, also with the listings that the runs bring.
    assert_eq!(asked.load(Ordering::Relaxed), TESTS + UNKNOWN);
    e.shutdown().unwrap();
}

/// Two that once hung do not keep the others waiting for the end of a run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_was_slow_in_another_worktree_is_no_part_of_a_quick_batch() {
    let slow = |n| [4, 5].contains(&n);
    let (_t, mut e, _) = started(
        "times-pack",
        200,
        move |n| if slow(n) { 590_000 } else { 10 },
    );
    let tiers = tiers(&mut e);
    let first: BTreeSet<_> = tiers[0].1.iter().cloned().collect();
    assert_eq!(first, set((0..TESTS).filter(|n| !slow(*n))), "{tiers:?}");
    e.shutdown().unwrap();
}

/// The time orders only files that wait for the same reason.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_time_from_another_worktree_puts_no_edit_behind_the_background() {
    let (t, mut e, _) = started("times-edit", 200, |n| if n == 7 { 590_000 } else { 1 });
    begun(&mut e);
    edit(&t, &mut e, "m07.mjs");
    let tiers = tiers(&mut e);
    assert_eq!(tiers[0], (Kind::Edit, vec![test(7)]), "{tiers:?}");
    assert_eq!(tiers[1].0, Kind::Backlog, "{tiers:?}");
    e.shutdown().unwrap();
}
