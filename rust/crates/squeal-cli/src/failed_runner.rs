//! 003-52: a runner that cannot start or list leaves its files out of every
//! daemon answer. The commands that speak for the whole worktree name it.
use crate::run::live::{Live, moved};
use squeal_json::Value;
use squeal_policy::{Kind, facts::PolicyFacts, load_policy};
use squeal_store::{
    ReadOptions, StoreKind,
    failed_runners::FailedRunners,
    layout::{StorePaths, resolve_common_dir, worktree_id_for},
};
use std::{
    io,
    path::Path,
    time::{Duration, Instant},
};

/// A retry that hangs must not hold a command longer than this.
const RETRY: Duration = Duration::from_secs(10);
/// A reason is an addition to an answer, so a locked store must not hold the answer.
const STORED: Duration = Duration::from_millis(500);
const REOPEN: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(50);

fn count(obs: &Value) -> i64 {
    obs["failedRunners"].as_i64().unwrap_or_default()
}
/// Which runners failed and why, when this observation has any.
pub(crate) fn why(root: &Path, obs: &Value) -> Option<String> {
    if count(obs) == 0 {
        return None;
    }
    Some(stored(root).unwrap_or_else(|| "a runner could not list its test files".into()))
}
/// The recorded reason, also when no daemon can answer for this worktree.
pub(crate) fn stored(root: &Path) -> Option<String> {
    stored_within(root, STORED)
}
fn stored_within(root: &Path, left: Duration) -> Option<String> {
    let paths = StorePaths::of(&resolve_common_dir(root).ok()??);
    let id = worktree_id_for(root).ok()?;
    let options = ReadOptions {
        retry: left,
        busy_timeout: left,
    };
    let row = squeal_store::read_with(&paths.store, StoreKind::Main, options, |s| {
        FailedRunners::read(s, &id)
    });
    row.ok()?.text()
}
/// Settings that configure no runner end the daemon's owner of this worktree, and its
/// registration outlives it for a moment. A command that comes right after their repair
/// waits for that registration to go, and opens a new one. It does so once: settings
/// that are still wrong end the new owner too, with their reason.
pub(crate) fn reopened<T>(
    root: &Path,
    end: Instant,
    mut open: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    let first = open();
    let left = end.saturating_duration_since(Instant::now());
    if first.is_ok() || left.is_zero() || stored_within(root, left.min(STORED)).is_none() {
        return first;
    }
    let by = end.min(Instant::now() + REOPEN);
    let gone = |e: io::Error| {
        matches!(
            e.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
        )
    };
    while !Live::connect(root, by, false).is_err_and(gone) {
        if Instant::now() >= by {
            return first;
        }
        std::thread::sleep(LOOK);
    }
    open()
}

/// No runner is left, so waiting longer lists nothing.
pub(crate) fn alone(obs: &Value) -> bool {
    count(obs) > 0 && obs["problem"].as_bool() == Some(true) && obs["ready"].as_bool() != Some(true)
}

/// The listing a request starts from. Only a refresh can say that no runner is left: the
/// daemon answers it after a whole discovery. A look can also land in a listing that the
/// next change started, or in a scan that change broke off, so it asks for a refresh again.
pub(crate) fn listed(
    end: Instant,
    observation: impl Fn(&Value) -> &Value,
    mut refresh: impl FnMut() -> io::Result<Value>,
    mut look: impl FnMut() -> io::Result<Value>,
) -> io::Result<Value> {
    loop {
        let first = refresh()?;
        if alone(observation(&first)) {
            return Ok(first);
        }
        let seen = retried(first, end, &observation, &mut look)?;
        if observation(&seen)["ready"].as_bool() == Some(true) {
            return Ok(seen);
        }
        if Instant::now() >= end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(LOOK);
    }
}

/// The call that made `first` also asked for a retry. Give it a moment: a
/// repaired runner's files then belong to the request. Its listing can land
/// between two pages of a look; the next look reads it whole.
fn retried(
    first: Value,
    end: Instant,
    observation: impl Fn(&Value) -> &Value,
    mut next: impl FnMut() -> io::Result<Value>,
) -> io::Result<Value> {
    let end = end.min(Instant::now() + RETRY);
    let mut seen = first;
    let retrying = |obs: &Value| obs["failedRetrying"].as_bool() == Some(true) && !alone(obs);
    while retrying(observation(&seen)) && Instant::now() < end {
        std::thread::sleep(LOOK);
        seen = match next() {
            Err(e) if moved(&e) => continue,
            answer => answer?,
        };
    }
    Ok(seen)
}

/// How to run the tests without Squeal, for the runners this repository has.
pub(crate) fn by_hand(root: &Path) -> Option<String> {
    let facts = PolicyFacts::of(root, &load_policy(root)).ok()?;
    let commands: Vec<_> = facts
        .listing_runners()
        .iter()
        .map(|kind| match kind {
            Kind::Vitest => "`npx vitest run`",
            Kind::Jest => "`npx jest`",
            Kind::NodeTest => "`node --test`",
            Kind::Pytest => "`pytest`",
        })
        .collect();
    (!commands.is_empty()).then(|| commands.join(" and "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::object;
    use std::cell::RefCell;

    fn obs(ready: bool, failed: i64, retrying: bool, problem: bool) -> Value {
        object! {"ready"=>ready,"failedRunners"=>failed,"failedRetrying"=>retrying,"problem"=>problem}
    }
    /// The answer, and how many refreshes and looks it took.
    fn run(refreshes: &[Value], looks: &[Value]) -> (Value, usize, usize) {
        let next = |all: &[Value], n: &RefCell<usize>| {
            *n.borrow_mut() += 1;
            Ok(all[*n.borrow() - 1].clone())
        };
        let (r, l) = (RefCell::new(0), RefCell::new(0));
        let end = Instant::now() + Duration::from_secs(60);
        let seen = listed(end, |v| v, || next(refreshes, &r), || next(looks, &l)).unwrap();
        (seen, r.into_inner(), l.into_inner())
    }

    #[test]
    fn a_look_that_finds_no_listing_asks_for_a_refresh_and_is_never_the_answer() {
        let (whole, retrying) = (obs(true, 0, false, false), obs(true, 1, true, false));
        for between in [
            // The runner is back, and a later change already lists again.
            obs(false, 0, false, false),
            // That change broke off a scan. The other runner is not failed.
            obs(false, 1, false, true),
            obs(false, 1, true, true),
        ] {
            let refreshes = [retrying.clone(), whole.clone()];
            assert_eq!(run(&refreshes, &[between]), (whole.clone(), 2, 1));
        }
    }

    #[test]
    fn a_refresh_that_finds_no_runner_ends_at_once() {
        let none = obs(false, 1, true, true);
        assert_eq!(run(std::slice::from_ref(&none), &[]), (none, 1, 0));
    }

    #[test]
    fn a_listing_that_never_lands_ends_at_the_deadline() {
        let end = Instant::now() + Duration::from_millis(120);
        let refresh = || Ok(obs(false, 0, false, false));
        let e = listed(end, |v| v, refresh, || unreachable!()).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
    }
}
