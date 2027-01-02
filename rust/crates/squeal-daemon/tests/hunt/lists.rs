//! 032-1413. With `HUNT_LISTS=1` the engines share import lists, as those of a
//! daemon do, and remember which ones they made. An engine that is asked to end
//! rests before, as that is when it stores the lists of an edit.
//! Nothing else in the hunt does this: without it no list of another engine counts.
use super::{life::Life, steps::Step};
use crate::{hunt_engine::journal::Repo, walks::Walks};
use squeal_engine::assembly::{WalkStore, WorktreeEngine};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

/// An engine at rest keeps its graph packed, and worktrees that have the same one
/// keep it once (032-1413). The next work unpacks it.
pub const STEP: &Step = &Step {
    name: "rest",
    weight: 3,
    run: |h, at, _| {
        for tree in &mut h.trees {
            rest(tree);
        }
        format!("and the other one, {at} goes on")
    },
};

/// A package outside the worktree is one that nothing compares, so a link to
/// the Vitest of this repository would share nothing.
#[path = "../../../squeal-engine/tests/assembly/pnpm.rs"]
mod pnpm;
pub use pnpm::install;

pub fn asked() -> bool {
    std::env::var("HUNT_LISTS").is_ok_and(|v| v == "1")
}

pub fn share(repo: &Repo, e: &mut WorktreeEngine) {
    if asked() {
        e.share_walks(Arc::new(Walks::new(&repo.scratch).unwrap()));
    }
}

/// Or a clean hunt would say nothing of them.
pub fn were_shared(repo: &Repo) -> bool {
    !Walks::new(&repo.scratch).unwrap().is_empty()
}

/// False: it has work, and ends in the middle of it.
pub fn rest(life: &mut Life) -> bool {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        life.turn();
        if life.journal().engine_mut().quiet().unwrap() {
            // A thread of its own stores them.
            thread::sleep(Duration::from_secs(1));
            return true;
        }
    }
    false
}
