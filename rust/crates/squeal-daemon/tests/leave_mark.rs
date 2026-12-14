//! A second leave can have exactly the first one's TypeScript bytes.
use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Facts, Key, LeaveStamp, Slot},
    launch::ServerGuard,
    receipts::{Authority, Pin, Route},
    scratch::Scratch,
    settlement::{Action, Bundle, Error, Held},
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::{Harness, Hook, Origin};
use squeal_store::{StoreKind::Main, layout};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}
struct Rig {
    book: Authority<Held, ()>,
    writers: Writers,
    scratch: Scratch,
    root: PathBuf,
    _guard: ServerGuard,
    _dir: tempfile::TempDir,
}
impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            Command::new("sh")
                .args(["-c", "umask 077; exec git init -q"])
                .env_clear()
                .env("GIT_NO_REPLACE_OBJECTS", "1")
                .env("PATH", "/usr/bin:/bin")
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        let scratch = Scratch::initialize(&root).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let book = Authority::new(
            Route {
                server: "a".repeat(32),
                registration: "b".repeat(32),
                root: root.to_str().unwrap().into(),
            },
            &writers,
        );
        Self {
            book,
            writers,
            scratch,
            root,
            _guard: guard,
            _dir: dir,
        }
    }
    fn write<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
    ) -> T {
        match self.submit(f) {
            Completion::Committed(v) => v,
            _ => panic!("fixture job failed"),
        }
    }
    fn mark(&self, c: &consumers::Pin) -> LeaveStamp {
        let c = c.clone();
        self.write(move |tx| c.mark_leaving(tx, 3))
    }
    fn submit<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
    ) -> Completion<T> {
        let wt = layout::worktree_id_of_real_path(self.root.to_str().unwrap());
        let mut ticket = self
            .writers
            .writer(Main)
            .submit(Job::new(wt, Priority::Edit, f))
            .unwrap();
        let by = end();
        loop {
            match ticket.poll() {
                Some(result) => return result,
                None => {
                    assert!(Instant::now() < by);
                    thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
    fn register(&self, agent: &str) -> (Pin, consumers::Pin) {
        let key = Key::new(
            &layout::worktree_id_of_real_path(self.root.to_str().unwrap()),
            "s",
            agent,
        )
        .unwrap();
        let c = self.write(move |tx| {
            Ok(consumers::open(
                tx,
                &key,
                &Origin::Start { source: None },
                &Facts::new(1, Harness::ClaudeCode),
            )?
            .consumer)
        });
        let p = self
            .book
            .enroll(Hook {
                harness: Harness::ClaudeCode,
                session: "s".into(),
                agent: agent.into(),
                action: c.generation().clone(),
            })
            .unwrap();
        let active = self
            .book
            .immediate(&p, &c, Action::Resume, end(), |_| Ok(true))
            .unwrap();
        (active, c)
    }
    fn read<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T>) -> T {
        snapshot(&self.scratch, Main, f).unwrap()
    }
}

#[test]
fn held_clear_loses_to_same_ms_remark_without_turn_rotation() {
    let r = Rig::new();
    let (p, c) = r.register("child");
    let mark = || {
        r.book
            .immediate(&p, &c, Action::Leaving(Some(3)), end(), |_| Ok(true))
            .unwrap()
    };
    let before = r.read(|tx| c.turn_stamp(tx));
    mark();
    let stamp = r.read(|tx| c.leave_stamp(tx)).unwrap();
    let lease = r.book.reserve(&p, end()).unwrap();
    let bundle = r.read(|tx| {
        Bundle::new(&c)
            .heard_at_stop(tx, true)?
            .clear_marked_at_stop(tx, stamp, |_| Ok(true))
    });
    let report = r.book.offer(lease, bundle).unwrap();
    mark();
    assert!(matches!(
        r.book.verdict(&p, &report, true, 4, end()),
        Err(Error::Stale)
    ));
    r.read(|tx| {
        assert!(before.current(tx)?);
        assert_eq!(
            c.read(tx, Slot::Leaving)?.stored(),
            Some(&squeal_json::object! {"at"=>3})
        );
        assert!(
            consumers::candidates(tx, &c.key().identity().worktree_id)?[0]
                .last_delivered_at
                .is_none()
        );
        Ok(())
    });
}

#[test]
fn active_resume_invalidates_prelude_and_immediate_clear_even_after_remark() {
    let r = Rig::new();
    let (p, c) = r.register("child");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let first = r.mark(&c);
    assert_eq!(first.at(), 3);
    let resumed = r
        .book
        .immediate(&p, &c, Action::Resume, end(), |_| Ok(true))
        .unwrap();
    assert_eq!(p.turn(), resumed.turn());
    r.read(|tx| {
        assert!(turn.current(tx)?);
        assert!(!first.current(tx, &c)?);
        assert!(c.leave_stamp(tx)?.is_none());
        Ok(())
    });
    let next = r.mark(&c);
    assert!(first != next);
    let exact = c.clone();
    assert!(matches!(
        r.book
            .immediate(&resumed, &c, Action::Leaving(None), end(), move |tx| first
                .current(tx, &exact)),
        Err(Error::Stale)
    ));
    assert!(r.read(|tx| next.current(tx, &c)));
    let lease = r.book.reserve(&resumed, end()).unwrap();
    let mut bundle = Bundle::new(&c);
    bundle
        .patches
        .push(r.read(|tx| c.patch(tx, consumers::Change::Leaving(3))));
    // A re-mark must never look like a guard to held admission.
    assert!(matches!(r.book.offer(lease, bundle), Err(Error::Stale)));
}

#[test]
fn corrupted_pair_never_counts_as_absence_or_authority() {
    let r = Rig::new();
    let (_, c) = r.register("child");
    let stamp = r.mark(&c);
    let id = c.key().identity();
    let key = format!("dev.consumer-leave:{}", id.worktree_id);
    let original: String =
        r.read(|tx| tx.query_row("SELECT value FROM meta WHERE key=?", [&key], |r| r.get(0)));
    for value in [
        "{}".to_string(),
        original.replace(&c.generation().0, "g00000000000000000000000000000000"),
        original.replace(":3", ":4"),
        original.replace('/', "/z"),
        original.replace(":3", ":03"),
    ] {
        assert_ne!(value, original);
        let key = key.clone();
        r.write(move |tx| tx.execute("UPDATE meta SET value=? WHERE key=?", (&value, &key)));
        r.read(|tx| {
            assert!(c.leave_stamp(tx).is_err());
            assert!(stamp.current(tx, &c).is_err());
            assert!(c.read(tx, Slot::Leaving).is_err());
            Ok(())
        });
    }
}

#[test]
fn rollback_restores_both_halves_and_the_original_guard() {
    let r = Rig::new();
    let (_, c) = r.register("child");
    let first = r.mark(&c);
    let prior = r.read(|tx| c.read(tx, Slot::Leaving));
    assert!(prior.leave_stamp() == Some(first));
    let exact = c.clone();
    let failure = r.submit(move |tx| {
        let next = exact.mark_leaving(tx, 5)?;
        assert!(next.current(tx, &exact)?);
        assert!(!first.current(tx, &exact)?);
        Err::<(), _>(rusqlite::Error::InvalidQuery)
    });
    assert!(matches!(failure, Completion::RolledBack { .. }));
    assert!(r.read(|tx| first.current(tx, &c)));
    let patch = prior.clear();
    assert!(r.write(move |tx| consumers::apply(tx, std::slice::from_ref(&patch))));
    assert!(r.read(|tx| c.leave_stamp(tx)).is_none());
}

#[path = "leave_mark/departure.rs"]
mod departure;
