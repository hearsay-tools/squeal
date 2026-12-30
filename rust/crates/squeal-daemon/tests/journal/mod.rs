use crate::engine::journal as fixture;
use fixture::*;
use squeal_daemon::{journal::Progress, ledger};
use squeal_engine::assembly::Write;

#[test]
fn lost_first_reply_is_fenced_before_reusing_token_one() {
    let repo = Repo::new();
    let mut a = repo.start("alpha");
    a.engine_mut().step(0, 100).unwrap();
    assert!(matches!(
        a.engine().pending(),
        Some((1, Write::Revision(_)))
    ));
    assert!(matches!(a.poll(100).unwrap(), Progress::Pending));
    let id = a.engine().worktree().to_owned();
    // Leave the ticket unread even if the writer has already replied.
    a.retire().unwrap();
    let mut b = repo.start("beta");
    assert!(repo.read(|tx| Ok(!ledger::load(tx, &id)?.rows.is_empty())));
    assert!(matches!(b.poll(101).unwrap(), Progress::Idle));
    b.engine_mut().step(0, 101).unwrap();
    assert!(matches!(
        b.engine().pending(),
        Some((1, Write::Revision(_)))
    ));
    assert!(matches!(b.poll(101).unwrap(), Progress::Pending));
    assert_eq!(b.engine().pending().unwrap().0, 1);
    assert!(commit(&mut b).is_empty());
    assert!(b.engine().pending().is_none());
    assert!(matches!(b.poll(102).unwrap(), Progress::Idle));
    b.retire().unwrap();
}

mod absence;

mod captures;

mod recovery;

mod peers;

mod many_trees;

#[cfg(target_os = "linux")] // It measures with /proc.
mod cost;

#[cfg(target_os = "linux")]
mod cost1176;

mod faults;

mod growth;

mod handover;

mod lazy;
mod markers;

mod linked;

mod refined;

mod rested;

mod revision;

mod second;

mod serving;
