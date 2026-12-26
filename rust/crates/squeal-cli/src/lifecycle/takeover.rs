//! 032-769: a hook finds the stable's daemon still serving its worktree, as when
//! an open stable session brought it back after the update. As between two
//! stable versions (row 011-32), the older one is asked to leave. Until it has
//! left it holds the worktree's lock, so there are never two that record
//! results. A hook writes no claim: one that dies here leaves nothing behind.
use super::{Repo, legacy, store};
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const POLL: Duration = Duration::from_millis(10);

/// Waits until `end` for it to leave. Why this Squeal cannot serve yet, or None
/// when no daemon of the stable is in its way.
pub(crate) fn take_over(root: &str, end: Instant) -> Option<String> {
    let repo = Repo::resolve(PathBuf::from(root)).ok()?;
    let left = || end.saturating_duration_since(Instant::now());
    let record = repo.read_within(left()).ok()?.record?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let (mut leaves, mut refused) = (false, false);
    while !store::free(&repo).ok()? {
        if !leaves {
            match legacy::ping_by(&repo, Some(&record), now.as_millis() as i64, Some(end)) {
                // Its record outlived it: another one holds the lock.
                Ok(None) => return None,
                Ok(Some(p)) if p.phase == "stopping" => leaves = true,
                Ok(Some(p)) if p.matches(&record) => {
                    let answer = p.older().then(|| p.ask("step-down"));
                    if let Some(Ok(v)) = &answer
                        && v["steppingDown"].as_bool() == Some(true)
                    {
                        leaves = true;
                        // Its tests in flight end with this (row 011-31).
                        let _ = p.ask("stop");
                    }
                    refused = !leaves && !matches!(answer, Some(Err(_)));
                }
                // No answer in time, or another one took its place: ask again.
                _ => (),
            }
        }
        if refused || left().is_zero() {
            let version = &record.version;
            return Some(if leaves {
                format!(
                    "the daemon of Squeal {version} is still ending its work here; your next tool call after that starts this one"
                )
            } else if refused {
                format!(
                    "the daemon of Squeal {version} runs here and is not older; run `squeal stop`, then `squeal start`"
                )
            } else {
                format!(
                    "the daemon of Squeal {version} runs here and does not answer; `squeal start` tries again and shows the error"
                )
            });
        }
        thread::sleep(POLL.min(left()));
    }
    None
}
