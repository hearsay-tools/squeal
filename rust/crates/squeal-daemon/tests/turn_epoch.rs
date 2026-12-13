//! Durable observations outlive a scratch owner, not a turn or a generation.
use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Facts, Key, TurnStamp},
    launch::ServerGuard,
    receipts::{Authority, Pin, Route},
    scratch::Scratch,
    settlement::{Action, Error, Held},
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::{Harness, Hook, Origin, stop::Idle};
use squeal_store::{StoreKind::Main, layout};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn fixture() -> tempfile::TempDir {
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
    Scratch::initialize(&root).unwrap();
    dir
}

struct Owner {
    book: Authority<Held, ()>,
    writers: Writers,
    scratch: Scratch,
    root: String,
    _guard: ServerGuard,
}
impl Owner {
    fn open(path: &Path, incarnation: &str) -> Self {
        let root = path.canonicalize().unwrap();
        let scratch = Scratch::open(&root).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let root = root.to_str().unwrap().to_owned();
        let book = Authority::new(
            Route {
                server: incarnation.repeat(32),
                registration: incarnation.repeat(32),
                root: root.clone(),
            },
            &writers,
        );
        Self {
            book,
            writers,
            scratch,
            root: layout::worktree_id_of_real_path(&root),
            _guard: guard,
        }
    }
    fn read<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T>) -> T {
        snapshot(&self.scratch, Main, f).unwrap()
    }
    fn write<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
    ) -> T {
        let mut ticket = self
            .writers
            .writer(Main)
            .submit(Job::new(self.root.clone(), Priority::Edit, f))
            .unwrap();
        let by = end();
        loop {
            match ticket.poll() {
                Some(Completion::Committed(v)) => return v,
                Some(_) => panic!("fixture job failed"),
                None => {
                    assert!(Instant::now() < by);
                    thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
    fn register(&self, session: &str) -> consumers::Pin {
        let key = Key::new(&self.root, session, "main").unwrap();
        self.write(move |tx| {
            Ok(consumers::open(
                tx,
                &key,
                &Origin::Start { source: None },
                &Facts::new(1, Harness::ClaudeCode),
            )?
            .consumer)
        })
    }
    fn enroll(&self, c: &consumers::Pin) -> Pin {
        self.book
            .enroll(Hook {
                harness: Harness::ClaudeCode,
                session: c.key().identity().session_id.as_str().into(),
                agent: "main".into(),
                action: c.generation().clone(),
            })
            .unwrap()
    }
    fn stamp(&self, c: &consumers::Pin) -> TurnStamp {
        self.read(|tx| c.turn_stamp(tx))
    }
    fn act(&self, pin: &Pin, c: &consumers::Pin, action: Action) -> Pin {
        self.book
            .immediate(pin, c, action, end(), |_| Ok(true))
            .unwrap()
    }
}

fn idle() -> Action {
    Action::End {
        idle: Idle {
            revision: Some(0),
            handoff_ms: Some(1),
            ..Default::default()
        },
        at_revision: Some(0),
    }
}

#[test]
fn identical_idle_after_prompt_across_owners_rejects_the_original_observation() {
    let dir = fixture();
    let a = Owner::open(dir.path(), "a");
    let c = a.register("s");
    let p = a.enroll(&c);
    a.act(&p, &c, idle());
    let observation = |tx: &Transaction<'_>| {
        let raw: String = tx.query_row(
            "SELECT value FROM meta WHERE key=?",
            [format!("turn:{}", c.key().identity().worktree_id)],
            |r| r.get(0),
        )?;
        Ok((c.turn_stamp(tx)?, raw))
    };
    let (stamp, before) = a.read(observation);
    let lease = a.book.reserve(&p, end()).unwrap();
    let wake = a.read(|tx| squeal_daemon::settlement::Bundle::new(&c).wake(tx));
    let lost = a.book.offer(lease, wake).unwrap();
    drop(a);
    let b = Owner::open(dir.path(), "b");
    assert!(b.read(|tx| stamp.current(tx)));
    let q = b.enroll(&c);
    // Same durable observation, no transfer of the old owner's receipt.
    assert!(matches!(
        b.book.verdict(&q, &lost, true, 1, end()),
        Err(Error::Stale)
    ));
    assert!(b.read(|tx| stamp.current(tx)));
    let next = b.act(&q, &c, Action::Prompt);
    b.act(&next, &c, idle());
    drop(b);
    let d = Owner::open(dir.path(), "c");
    let restored = d.read(|tx| c.key().resolve(tx)).unwrap();
    let new_pin = d.enroll(&restored);
    assert_eq!(p.turn(), new_pin.turn());
    assert_eq!(d.read(observation).1, before);
    assert!(!d.read(|tx| stamp.current(tx)));
    let current = d.stamp(&restored);
    let stale = d
        .book
        .immediate(&new_pin, &restored, Action::Resume, end(), move |tx| {
            stamp.current(tx)
        });
    assert!(matches!(stale, Err(Error::Stale)));
    assert!(d.read(|tx| current.current(tx)));
    assert_eq!(d.read(observation).1, before);
}

#[test]
fn same_ms_replacement_and_departure_invalidate_only_that_generation() {
    let dir = fixture();
    let a = Owner::open(dir.path(), "a");
    let c = a.register("s");
    let peer = a.stamp(&a.register("peer"));
    let stamp = a.stamp(&c);
    let next = a.register("s");
    assert_eq!(next.registered_at(), c.registered_at());
    assert!(!a.read(|tx| stamp.current(tx)));
    assert!(a.read(|tx| Ok(c.turn_stamp(tx).is_err())));
    let replacement = a.stamp(&next);
    assert!(a.read(|tx| replacement.current(tx)));
    assert!(a.write(move |tx| next.end(tx, 1)));
    a.read(|tx| {
        assert!(!replacement.current(tx)?);
        assert!(peer.current(tx)?);
        let raw: String = tx.query_row(
            "SELECT value FROM meta WHERE key=?",
            [format!("dev.consumer-turn:{}", a.root)],
            |r| r.get(0),
        )?;
        let row = squeal_json::parse(&raw).unwrap();
        assert_eq!(row.as_object().unwrap().iter().count(), 1);
        assert!(row["peer\nmain"].as_str().is_some());
        Ok(())
    });
}

#[path = "turn_epoch/rotations.rs"]
mod rotations;
