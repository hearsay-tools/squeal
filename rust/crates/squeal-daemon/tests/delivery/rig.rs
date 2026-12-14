use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Facts, Key},
    context::{self, External, Presence},
    delivery,
    launch::ServerGuard,
    ledger, lifecycle,
    receipts::{Authority, Pin, Route},
    scratch::Scratch,
    settlement::Held,
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::{
    Harness, Hook, Lifecycle, Origin, PiRegistration,
    header::{Display, Rest},
};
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
    env: WorktreeEnv,
    owner: lifecycle::Owner,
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
        let rig = Self {
            owner: lifecycle::Owner::new(&scratch, &writers, context::forget),
            env,
            book,
            writers,
            scratch,
            root: layout::worktree_id_of_real_path(&root),
            _guard: guard,
            _dir: dir,
        };
        rig.write(move |tx| {
            ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
            Ok(())
        });
        rig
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
    fn read<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T>) -> T {
        snapshot(&self.scratch, StoreKind::Main, f).unwrap()
    }
    fn sql(&self, kind: StoreKind, sql: &str) {
        let sql = sql.replace("@wt", &self.root);
        self.job(
            kind,
            Job::new(self.root.clone(), Priority::Edit, move |tx| {
                tx.execute_batch(&sql)
            }),
        )
    }
    fn inputs(&self, at: i64, live: bool) -> External {
        let h = DaemonView::Alive {
            last_heartbeat_at: at,
            short: None,
            stopping: None,
            late: None,
        };
        let presence = if live {
            Presence {
                header: h.clone(),
                news: h,
                rest: Rest::None,
                edit_down: None,
                started: Some(1),
                scanned: true,
                version: Some(squeal_daemon::VERSION.into()),
            }
        } else {
            Presence::down(Default::default())
        };
        External::acquire(
            &self.scratch,
            &self.env,
            at,
            None,
            presence,
            VtPattern::Node24_21,
            end(),
        )
        .unwrap()
    }
    fn start(&self, session: &str, harness: Harness, source: &str) -> (Pin, consumers::Pin) {
        let hook = Hook {
            harness,
            session: session.into(),
            agent: "main".into(),
            action: Lifecycle::Open {
                process: None,
                origin: Origin::Start {
                    source: Some(source.into()),
                },
            },
        };
        self.open(session, harness, lifecycle::Open::Request(&hook))
    }
    fn open(
        &self,
        session: &str,
        harness: Harness,
        op: lifecycle::Open<'_>,
    ) -> (Pin, consumers::Pin) {
        let c = self
            .owner
            .open(
                self.env.root(),
                op,
                Seed(self.inputs(5, true), harness),
                sides(),
                &mut lifecycle::Offline,
                end(),
            )
            .unwrap()
            .unwrap()
            .opened
            .consumer;
        let pin = self
            .book
            .enroll(Hook {
                harness,
                session: session.into(),
                agent: "main".into(),
                action: c.generation().clone(),
            })
            .unwrap();
        (pin, c)
    }
    fn header(&self, p: &Pin, c: &consumers::Pin, harness: Harness, yes: bool) -> String {
        let lease = self.book.reserve(p, end()).unwrap();
        let (h, admission) = self.read(|tx| prepare_header(tx, c, harness));
        assert!(self.read(|tx| admission.revalidate(tx, &display())));
        assert!(h.vote && h.pi == (harness == Harness::Pi).then_some(PiRegistration::Included));
        let id = self.book.offer(lease, h.bundle).unwrap();
        assert_eq!(
            self.book.verdict(p, &id, yes, 6, end()).unwrap().is_some(),
            yes
        );
        h.text.unwrap().as_str().unwrap().into()
    }
}
use squeal_keys::volatile::VtPattern;
use squeal_presence::DaemonView;
use squeal_text::zone::UTC;
use squeal_worktree::WorktreeEnv;
fn prepare_header(
    tx: &Transaction<'_>,
    c: &consumers::Pin,
    harness: Harness,
) -> Result<(delivery::Prepared, delivery::Admission)> {
    delivery::Prepared::registration(
        tx,
        c,
        harness,
        &display(),
        None,
        delivery::Budget::Shared(squeal_hooks::header::MESSAGE_CAP),
    )
}
fn display() -> Display<'static> {
    static COMMAND: std::sync::LazyLock<squeal_json::JsString> =
        std::sync::LazyLock::new(|| "my sq".into());
    Display {
        command: &COMMAND,
        zone: &UTC,
    }
}
fn sides() -> lifecycle::Sides {
    lifecycle::Sides {
        code: Some(squeal_daemon::surfaces::Complexity {
            threshold: 20,
            max_file_bytes: 524288,
        }),
        lint: true,
        not_measured: vec![],
    }
}
struct Seed(External, Harness);
impl lifecycle::Seed for Seed {
    type Data = context::Seed;
    fn read(&self, tx: &Transaction<'_>, k: &Key) -> Result<(Facts, Self::Data)> {
        self.0.read(tx, k, self.1)
    }
    fn save(&self, tx: &Transaction<'_>, o: &consumers::Opened, d: &Self::Data) -> Result<()> {
        d.save(tx, o)
    }
}
