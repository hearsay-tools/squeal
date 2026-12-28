//! 032-1076. How many threads one look at a worktree's files may use: the
//! processors that background tests may fill (`background_ceiling`), less those
//! that the clone's runs hold now. With several worktrees at work a look is
//! done by one thread, as it was before.
use squeal_scheduler::capacity::{
    Capacity, Usage,
    host::{DEFAULT_BACKGROUND_SHARE, background_ceiling},
};

/// The engine names the workers of its own runs that have ended. They count
/// until their results are saved, and do nothing meanwhile.
pub(super) fn of_a_look(capacity: Capacity) -> impl Fn(usize) -> usize + Send + Sync {
    let cpus = squeal_presence::host::host_load().cpus.max(1) as usize;
    move |ended| free(cpus, capacity.usage(), ended)
}

fn free(cpus: usize, used: Usage, ended: usize) -> usize {
    let most = background_ceiling(DEFAULT_BACKGROUND_SHARE, cpus) as usize;
    let held = used.local.saturating_add(used.unleased);
    most.saturating_sub(held.saturating_sub(ended)).max(1)
}

#[test]
fn a_look_takes_only_what_the_runs_leave() {
    let used = |local, unleased| Usage {
        local,
        unleased,
        reserved: 0,
    };
    for (cpus, used, ended, threads) in [
        (16, used(0, 0), 0, 12),
        (16, used(8, 0), 0, 4),
        (16, used(8, 4), 0, 1),
        (16, used(8, 4), 4, 4),
        (4, used(0, 0), 0, 3),
        (4, used(0, 4), 4, 3),
        (1, used(0, 0), 0, 1),
        (1, used(0, 0), 9, 1),
    ] {
        assert_eq!(free(cpus, used, ended), threads, "{cpus} {used:?} {ended}");
    }
}
