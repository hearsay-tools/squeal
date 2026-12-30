use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Facts, Key},
    context::{Event, External, Presence},
    delivery,
    launch::ServerGuard,
    ledger, lifecycle,
    receipts::{Authority, Pin, Route},
    scratch::Scratch,
    settlement::{Action, Held},
    stop_facts,
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::{Harness, Hook, header::Display, news::TempRoots, stop::Idle};
use squeal_keys::volatile::VtPattern;
use squeal_store::{StoreKind::Main, layout};
use squeal_text::zone::UTC;
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    time::{Duration, Instant},
};

pub fn by() -> Instant {
    Instant::now() + Duration::from_secs(5)
}
const H: Harness = Harness::ClaudeCode;
pub struct Rig {
    pub book: Authority<Held, ()>,
    pub consumer: consumers::Pin,
    pin: Pin,
    writers: Writers,
    scratch: Scratch,
    env: WorktreeEnv,
    _guard: ServerGuard,
    _dir: tempfile::TempDir,
}
fn write<T: Send + 'static>(writers: &Writers, job: Job<T>) -> T {
    let mut ticket = writers.writer(Main).submit(job).unwrap();
    let deadline = by();
    loop {
        match ticket.poll() {
            Some(Completion::Committed(v)) => return v,
            Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                panic!("{error}")
            }
            None => {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}
impl Rig {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let env = WorktreeEnv::new(
            root.clone(),
            root.clone(),
            root.clone(),
            "/usr/bin/git".into(),
            None,
            Default::default(),
        )
        .unwrap();
        let root = root.to_str().unwrap().to_owned();
        let book = Authority::new(
            Route {
                server: "a".repeat(32),
                registration: "b".repeat(32),
                root: root.clone(),
            },
            &writers,
        );
        let wt = layout::worktree_id_of_real_path(&root);
        let consumer = write(
            &writers,
            Job::new(wt.clone(), Priority::Edit, move |tx| {
                ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
                tx.execute_batch(&"INSERT INTO revisions VALUES('@wt',1,1,NULL,0,'watch','[]');
                INSERT INTO test_file_keys VALUES('@wt','app','x','K',1,NULL);
                INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','case',0,1);
                INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES('@wt',1,'pass','current');".replace("@wt", &wt))?;
                // Seed the pass through the birth mark. No registration text is owed.
                Ok(
                    consumers::open_at_stop(tx, &Key::new(&wt, "s", "main")?, &Facts::new(2, H))?
                        .unwrap(),
                )
            }),
        );
        let pin = book
            .enroll(Hook {
                harness: H,
                session: "s".into(),
                agent: "main".into(),
                action: consumer.generation().clone(),
            })
            .unwrap();
        Self {
            book,
            consumer,
            pin,
            writers,
            scratch,
            env,
            _guard: guard,
            _dir: dir,
        }
    }
    /// Rows as a run leaves them, with the proof of that run.
    pub fn sql(&self, sql: &str) {
        self.rows(sql, true);
    }
    pub fn unproved(&self, sql: &str) {
        self.rows(sql, false);
    }
    fn rows(&self, sql: &str, proved: bool) {
        let wt = self.consumer.key().identity().worktree_id.clone();
        let sql = sql.replace("@wt", &wt);
        write(
            &self.writers,
            Job::new(wt.clone(), Priority::Edit, move |tx| {
                tx.execute_batch(&sql)?;
                if proved {
                    crate::prove::prove(tx, &wt)?;
                }
                Ok(())
            }),
        )
    }
    pub fn inspect<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T>) -> T {
        snapshot(&self.scratch, Main, f).unwrap()
    }
    pub fn end(&self, idle: Idle) -> Pin {
        self.end_on(&self.pin, idle)
    }
    pub fn end_on(&self, pin: &Pin, idle: Idle) -> Pin {
        self.book
            .immediate(
                pin,
                &self.consumer,
                Action::End {
                    idle,
                    at_revision: Some(1),
                },
                by(),
                |_| Ok(true),
            )
            .unwrap()
    }
    pub fn read(&self) -> std::io::Result<delivery::Delta> {
        self.read_then(|| {})
    }
    pub fn read_then(&self, after_main: impl FnOnce()) -> std::io::Result<delivery::Delta> {
        let ext = External::acquire(
            &self.scratch,
            &self.env,
            10,
            None,
            Presence::down(Default::default()),
            VtPattern::Node24_21,
            by(),
        )?;
        let req = delivery::Request {
            writing: None,
            pin: &self.consumer,
            harness: H,
            handed: None,
            event: Event::Idle,
            edited: false,
            existing: None,
            at: 10,
            at_revision: None,
            display: &Display {
                command: &"sq".into(),
                zone: &UTC,
            },
            roots: &TempRoots::new::<&str>(&[]),
            sides: &lifecycle::Sides {
                code: None,
                lint: false,
                not_measured: vec![],
            },
        };
        let draft = snapshot(&self.scratch, Main, |tx| {
            let since = stop_facts::code_seen_up_to(tx, self.consumer.key())?;
            delivery::read(tx, &req, &ext, None, None, since)
        })?;
        after_main();
        draft.finish(&self.scratch)
    }
    pub fn quiet(&self, pin: &Pin) {
        let lease = self.book.reserve(pin, by()).unwrap();
        let d = self.read().unwrap().prepared;
        assert!(!d.vote && d.text.is_none());
        let tests = d.bundle.tests.unwrap();
        assert!(tests.updates.is_empty() && tests.advance.is_none());
        self.book.release(lease).unwrap();
    }
    pub fn accept(&self, pin: &Pin, words: &str) -> Pin {
        let lease = self.book.reserve(pin, by()).unwrap();
        let d = self.read().unwrap();
        assert!(d.prepared.vote && d.missing.is_empty());
        let text = d.prepared.text.unwrap();
        let s = text.as_str().unwrap();
        // A run that left no key has no saved result, so there is none to be stale (032-875).
        let told = s.contains("stale") || s.contains("not a saved result");
        assert!(s.contains(words) && told, "{s}");
        let id = self.book.offer(lease, d.prepared.bundle).unwrap();
        self.book
            .verdict(pin, &id, true, 11, by())
            .unwrap()
            .unwrap()
            .pin
    }
    pub fn close(self) {
        self.writers.close().unwrap();
    }
}
