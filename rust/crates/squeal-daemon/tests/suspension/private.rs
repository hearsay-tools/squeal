use super::*;
use squeal_daemon::{
    consumers::{self, Facts, Key, Slot},
    receipts::{Pin, Private, Suspended},
    settlement::Bundle,
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::{Harness, Hook, Origin, ReportId};
use squeal_store::{StoreKind, layout};
use std::thread;

#[path = "process.rs"]
mod process;

impl Fixture {
    fn register(&self, agent: &str) -> consumers::Pin {
        let _guard = ServerGuard::acquire(&self.scratch).unwrap();
        let writers = Writers::open(&self.scratch).unwrap();
        let id = layout::worktree_id_of_real_path(self.root.to_str().unwrap());
        let key = Key::new(&id, "s", agent).unwrap();
        let job = Job::new(id, Priority::Edit, move |tx| {
            Ok(consumers::open(
                tx,
                &key,
                &Origin::Start {
                    source: Some("resume".into()),
                },
                &Facts::new(1, Harness::ClaudeCode),
            )?
            .consumer)
        });
        let mut ticket = writers.writer(StoreKind::Main).submit(job).unwrap();
        writers.close().unwrap();
        let Some(Completion::Committed(c)) = ticket.poll() else {
            panic!("register")
        };
        c
    }

    fn offer(&self, c: &consumers::Pin, by: Instant) -> (Private<()>, Pin, ReportId) {
        offer(&self.scratch, &self.root, c, by)
    }
    fn suspend(&self, c: &consumers::Pin) -> (Suspended<()>, ReportId) {
        let (p, pin, id) = self.offer(c, end());
        (p.suspend(pin, id.clone()).unwrap(), id)
    }
    fn owed(&self, c: &consumers::Pin) -> bool {
        snapshot(&self.scratch, StoreKind::Main, |tx| {
            Ok(c.read(tx, Slot::RegistrationOwed)?.primer().is_some())
        })
        .unwrap()
    }
}

#[test]
fn a_whole_intervening_lifetime_with_identical_debt_rejects_the_vote() {
    let f = Fixture::new();
    let c = f.register("main");
    let (old, id) = f.suspend(&c);
    drop(ServerGuard::acquire(&f.scratch).unwrap());
    assert!(
        old.verdict(&id, true, 2, end(), |_, _, _, _| unreachable!())
            .is_err()
    );
    assert!(f.owed(&c));
    let (new, id) = f.suspend(&c);
    assert!(
        new.verdict(&id, true, 3, end(), |_, _, _, _| unreachable!())
            .unwrap()
            .is_some()
    );
    assert!(!f.owed(&c));
}

#[test]
fn a_stale_vote_cannot_unlink_a_subsequent_private_offer() {
    let f = Fixture::new();
    let c = f.register("main");
    let (a, first) = f.suspend(&c);
    let (b, second) = f.suspend(&c);
    assert!(
        a.verdict(&first, true, 2, end(), |_, _, _, _| unreachable!())
            .is_err()
    );
    assert!(f.owed(&c));
    b.verdict(&second, true, 3, end(), |_, _, _, _| unreachable!())
        .unwrap();
    assert!(!f.owed(&c));
}

#[test]
fn missing_negative_wrong_or_expired_vote_leaves_debt_and_no_witness() {
    use squeal_daemon::receipts::PrivateError;
    let f = Fixture::new();
    assert!(Private::<()>::open(&f.scratch, &f.root, end()).is_err());
    assert!(!consumers::has_store(&f.scratch).unwrap());
    let c = f.register("main");
    let path = f.scratch.socket().unwrap().with_extension("suspended");
    drop(f.suspend(&c));
    assert!(!path.exists());
    let (b, id) = f.suspend(&c);
    assert!(
        b.verdict(&id, false, 3, end(), |_, _, _, _| unreachable!())
            .unwrap()
            .is_none()
    );
    assert!(!path.exists());
    let (b, stale) = f.suspend(&c);
    drop(ServerGuard::acquire(&f.scratch).unwrap());
    assert!(
        b.verdict(&stale, false, 3, end(), |_, _, _, _| unreachable!())
            .is_err()
    );
    let (b, _) = f.suspend(&c);
    assert!(matches!(
        b.verdict(&id, true, 3, end(), |_, _, _, _| unreachable!()),
        Err(PrivateError::Stale)
    ));
    assert!(!path.exists());
    let by = Instant::now() + Duration::from_millis(500);
    let (p, pin, id) = f.offer(&c, by);
    let b = p.suspend(pin, id.clone()).unwrap();
    thread::sleep(by.saturating_duration_since(Instant::now()));
    assert!(matches!(
        b.verdict(&id, true, 3, end(), |_, _, _, _| unreachable!()),
        Err(PrivateError::Expired)
    ));
    assert!(!path.exists());
    assert!(f.owed(&c));
}

#[test]
fn busy_lifetime_and_unsafe_socket_fail_closed() {
    use squeal_daemon::receipts::PrivateError;
    let f = Fixture::new();
    let c = f.register("main");
    let (b, id) = f.suspend(&c);
    let peer = ServerGuard::acquire(&f.scratch).unwrap();
    let result = b.verdict(&id, true, 3, end(), |_, _, _, _| unreachable!());
    assert!(
        matches!(result, Err(PrivateError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock)
    );
    drop(peer);
    let (b, id) = f.suspend(&c);
    let path = f.scratch.socket().unwrap();
    std::os::unix::fs::symlink(&f.root, &path).unwrap();
    assert!(
        b.verdict(&id, true, 3, end(), |_, _, _, _| unreachable!())
            .is_err()
    );
    assert!(path.is_symlink());
    fs::remove_file(path).unwrap();
    drop(ServerGuard::acquire(&f.scratch).unwrap());
    assert!(f.owed(&c));
}

#[test]
fn no_suspension_for_a_parked_wait_or_failed_drain() {
    use squeal_daemon::receipts::{PrivateError, WaitKind};
    let f = Fixture::new();
    let c = f.register("main");
    let (p, pin, id) = f.offer(&c, end());
    p.book().wait(&pin, WaitKind::Idle, end(), ()).unwrap();
    assert!(matches!(p.suspend(pin, id), Err(PrivateError::Stale)));
    let (p, pin, id) = f.offer(&c, end());
    // Do not poll the ticket before the guaranteed rollback. Close must still
    // join the producer and observe the failure before releasing lifetime.
    let mut ticket = p
        .book()
        .synchronize::<()>(&pin, end(), |_| Err(rusqlite::Error::InvalidQuery))
        .unwrap();
    assert!(matches!(p.suspend(pin, id), Err(PrivateError::Drain)));
    assert!(matches!(ticket.poll(), Some(Completion::RolledBack { .. })));
    assert!(
        !f.scratch
            .socket()
            .unwrap()
            .with_extension("suspended")
            .exists()
    );
    drop(ServerGuard::acquire(&f.scratch).unwrap());
    assert!(f.owed(&c));
}

#[test]
fn departure_sees_the_committed_pin_before_exclusivity_ends() {
    use squeal_daemon::lifecycle::Offline;
    let f = Fixture::new();
    let c = f.register("child");
    let (b, id) = f.suspend(&c);
    let result = b
        .verdict(&id, true, 3, end(), |owner, book, pin, by| {
            assert_eq!(
                ServerGuard::acquire(&f.scratch).unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            assert!(!f.owed(&c));
            book.revoke(pin).unwrap();
            owner.end_child(&f.root, &c, Harness::ClaudeCode, 3, &mut Offline, by)
        })
        .unwrap()
        .unwrap();
    assert!(result.end_child);
    assert!(!snapshot(&f.scratch, StoreKind::Main, |tx| c.current(tx)).unwrap());
    drop(ServerGuard::acquire(&f.scratch).unwrap());
}

fn offer(
    scratch: &Scratch,
    root: &Path,
    c: &consumers::Pin,
    by: Instant,
) -> (Private<()>, Pin, ReportId) {
    let private = Private::open(scratch, root, end()).unwrap();
    let book = private.book();
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: c.key().identity().agent_id.clone().into(),
        action: c.generation().clone(),
    };
    let pin = book.enroll(hook).unwrap();
    let lease = book.reserve(&pin, by).unwrap();
    let clear = snapshot(scratch, StoreKind::Main, |tx| {
        Ok(c.read(tx, Slot::RegistrationOwed)?.clear())
    })
    .unwrap();
    let mut bundle = Bundle::new(c).registration(clear, |_, _| Ok(())).unwrap();
    if c.key().identity().agent_id != "main" {
        bundle = bundle.end_child_after_acceptance();
    }
    let id = book.offer(lease, bundle).unwrap();
    (private, pin, id)
}

#[test]
fn replacing_a_witness_with_identical_bytes_cannot_authorize_or_unlink_it() {
    let f = Fixture::new();
    let c = f.register("main");
    let (b, id) = f.suspend(&c);
    let path = f.scratch.socket().unwrap().with_extension("suspended");
    let bytes = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .mode(0o600)
        .create_new(true)
        .open(&path)
        .unwrap()
        .write_all(&bytes)
        .unwrap();
    assert!(
        b.verdict(&id, true, 3, end(), |_, _, _, _| unreachable!())
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::remove_file(path).unwrap();
    assert!(f.owed(&c));
}

#[test]
fn a_pin_for_an_identical_generation_cannot_transfer_between_books() {
    let f = Fixture::new();
    let c = f.register("main");
    let (a, old, _) = f.offer(&c, end());
    a.close().unwrap();
    let (b, _, report) = f.offer(&c, end());
    assert!(b.suspend(old, report).is_err());
    assert!(f.owed(&c));
}
