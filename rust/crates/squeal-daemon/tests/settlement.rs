use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Facts, Key, Slot},
    launch::ServerGuard,
    receipts::{Authority, Pin, Route},
    scratch::Scratch,
    settlement::{Action, Bundle, Error, Held},
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::{Harness, Hook, Origin};
use squeal_store::{StoreKind, layout};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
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
    root: String,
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
        let root = root.to_str().unwrap().to_owned();
        let book = Authority::new(
            Route {
                server: "a".repeat(32),
                registration: "b".repeat(32),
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
            _dir: dir,
        }
    }
    fn job<T: Send + 'static>(&self, kind: StoreKind, job: Job<T>) -> T {
        let mut ticket = self.writers.writer(kind).submit(job).unwrap();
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
    fn write<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
    ) -> T {
        self.job(
            StoreKind::Main,
            Job::new(self.root.clone(), Priority::Edit, f),
        )
    }
    fn register(&self, session: &str) -> (Pin, consumers::Pin) {
        self.register_agent(session, "main")
    }
    fn register_agent(&self, session: &str, agent: &str) -> (Pin, consumers::Pin) {
        let key = Key::new(&self.root, session, agent).unwrap();
        let c = self.write(move |tx| {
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
        let pin = self
            .book
            .enroll(Hook {
                harness: Harness::ClaudeCode,
                session: session.into(),
                agent: agent.into(),
                action: c.generation().clone(),
            })
            .unwrap();
        (pin, c)
    }
    fn read<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T>) -> T {
        snapshot(&self.scratch, StoreKind::Main, f).unwrap()
    }
}

#[test]
fn rejected_wake_leaves_idle_but_wait_record_can_commit_while_held() {
    let r = Rig::new();
    let (pin, c) = r.register("one");
    let pin = r
        .book
        .immediate(
            &pin,
            &c,
            Action::End {
                idle: squeal_hooks::stop::Idle {
                    revision: Some(0),
                    handoff_ms: Some(3),
                    ..Default::default()
                },
                at_revision: Some(0),
            },
            end(),
            |_| Ok(true),
        )
        .unwrap();
    let lease = r.book.reserve(&pin, end()).unwrap();
    let bundle = r.read(|tx| Bundle::new(&c).wake(tx));
    let report = r.book.offer(lease, bundle).unwrap();
    r.book
        .immediate(&pin, &c, Action::RecordWait, end(), |_| Ok(true))
        .unwrap();
    assert!(matches!(
        r.book.immediate(
            &pin,
            &c,
            Action::TakeHold {
                holds: 0,
                handoff_ms: 3,
                revision: 0
            },
            end(),
            |_| Ok(true)
        ),
        Err(Error::Busy)
    ));
    r.book.verdict(&pin, &report, false, 2, end()).unwrap();
    r.read(|tx| {
        assert!(c.turn(tx)?.idle.is_some());
        assert!(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode));
        Ok(())
    });
    let taken = r
        .book
        .immediate(
            &pin,
            &c,
            Action::TakeHold {
                holds: 0,
                handoff_ms: 3,
                revision: 0,
            },
            end(),
            |_| Ok(true),
        )
        .unwrap();
    assert!(r.book.reserve(&pin, end()).is_err());
    assert!(r.book.reserve(&taken, end()).is_ok());
    assert_eq!(r.read(|tx| c.turn(tx)).holds, 1);
}

#[path = "settlement/delivery.rs"]
mod delivery;
#[path = "settlement/sides.rs"]
mod sides;
#[path = "settlement/turns.rs"]
mod turns;

#[path = "settlement/loss.rs"]
mod loss;
#[path = "settlement/observer.rs"]
mod observer;
#[path = "settlement/prelude.rs"]
mod prelude;
