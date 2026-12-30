//! For tests: whether a worktree has the proof that each key and state of its
//! files was looked at.
use super::*;
use crate::journal::queue::Request;

/// As a listing that looked at all of them.
pub(crate) fn listed(writer: &Writer, id: &str) {
    let listing = Job::journal(id, Priority::Reconcile, |_, _| Ok(((), Effect::Verified)));
    Request::new(listing).wait(writer).unwrap();
}

pub(crate) fn holds(writer: &Writer, id: &str) -> bool {
    let read = Job::journal(id, Priority::Ledger, |_, yes| Ok((yes, Effect::Unchanged)));
    Request::new(read).wait(writer).unwrap()
}
