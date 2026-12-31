//! 032-1104: a direct waiter can give up its watch, not its news.
use super::*;
use squeal_store::layout::worktree_id_of_real_path;

#[test]
fn only_the_confirmed_empty_wait_can_yield() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let e = engine(&s);
    let w = during(&s, silent(), |_| pending(admit(&s).unwrap()));
    assert!(e.answering(), "tentative");
    let w = pending(s.call(Action::Poll(w)).unwrap());
    assert!(!e.answering(), "confirmed and empty");
    s.call(Action::Cancel(w)).unwrap();
    let w = s.park();
    assert!(e.answering(), "unstamped");
    s.call(Action::Cancel(w)).unwrap();
}

#[test]
fn new_files_keep_the_waiters_place() {
    let f = Fixture::new();
    let id = f.register();
    // The fixture has no runner. That is news, and would wake at once (032-1276).
    let row = squeal_store::failed_runners::key(&worktree_id_of_real_path(
        f.settings.root.to_str().unwrap(),
    ));
    let forget = "DELETE FROM meta WHERE key=? RETURNING 1";
    wait(|| {
        let row = row.clone();
        let gone = move |tx: &rusqlite::Transaction<'_>| {
            use rusqlite::OptionalExtension;
            tx.query_row(forget, [&row], |_| Ok(())).optional()
        };
        let mut ticket = f.service.writers[0]
            .submit(Job::new("no runner", Priority::Edit, gone))
            .unwrap();
        let mut done = None;
        wait(|| {
            done = ticket.poll();
            done.is_some()
        });
        matches!(done, Some(writer::Completion::Committed(Some(()))))
    });
    let s = Session::new(&f, &id, "s", Harness::ClaudeCode);
    s.seed(Idle {
        new_test_files: true,
        ..Idle::default()
    });
    pending(admit(&s).unwrap());
    assert!(engine(&s).answering());
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pending_key_keeps_the_waiters_place() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    l.blocked();
    assert_eq!(s.end_late(now_ms()), None);
    assert!(matches!(
        s.idle().unwrap().owed.get(&FILE.into()),
        Some(Saved::Key(Some(_)))
    ));
    pending(admit(&s).unwrap());
    assert!(engine(&s).answering());
    l.release();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_new_end_with_an_untold_failure_keeps_the_waiters_place() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    assert!(s.idle().is_none());
    let w = pending(admit(&s).unwrap());
    let e = engine(&s);
    assert!(!e.answering());
    l.edit(RED);
    l.settled();
    // The SessionStart waiter has not polled since before the late End.
    assert_eq!(s.end_late(now_ms()), None);
    assert!(s.idle().unwrap().owed.contains_key(&FILE.into()));
    assert!(e.answering());
    let report = s.wake(Action::Poll(w));
    s.vote(report, true);
}
