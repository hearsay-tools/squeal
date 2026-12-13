//! The Stop entries share a pinned set of facts, not an already formatted news line.
use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Key, Pin},
    context::{External, Presence, Status},
    delivery,
    launch::ServerGuard,
    ledger,
    lifecycle::Sides,
    scratch::Scratch,
    stop_facts::{self, Facts, Policy},
    stop_text, surfaces, test_news,
    writer::{self, Completion, Job, Priority, Writers},
};
use squeal_hooks::{
    Event, Harness, Origin,
    header::Display,
    news::TempRoots,
    stop::{self, FastAction, SlowAction},
};
use squeal_keys::volatile::VtPattern;
use squeal_presence::Down;
use squeal_store::StoreKind;
use squeal_text::{js, zone::UTC};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    time::{Duration, Instant},
};

const COMMAND: &str = "'/path to/sq'";
const CHECKS: &str = r#"{"checks":[
  {"name":"earlier","runner":"vitest","tests":["**/b"],"at":"stop"},
  {"name":"later","runner":"vitest","tests":["**/a"],"at":"stop","after":["earlier"]},
  {"name":"last","lint":["oxlint"],"at":"stop"}],"lint":{"enabled":true,"blocking":true},
  "complexity":{"blocking":true},"stop":{"maxHolds":2}}"#;

const CODE: surfaces::Complexity = surfaces::Complexity {
    threshold: 20,
    max_file_bytes: 524288,
};
fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}
struct Rig {
    pin: Pin,
    writers: Writers,
    env: WorktreeEnv,
    scratch: Scratch,
    _guard: ServerGuard,
    _dir: tempfile::TempDir,
}
fn write<T: Send + 'static>(writers: &Writers, kind: StoreKind, job: Job<T>) -> T {
    let mut ticket = writers.writer(kind).submit(job).unwrap();
    let by = end();
    loop {
        match ticket.poll() {
            Some(Completion::Committed(v)) => return v,
            Some(_) => panic!("fixture job failed"),
            None => {
                assert!(Instant::now() < by);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}
impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            Command::new("/bin/sh")
                .args(["-c", "umask 077; exec /usr/bin/git init -q"])
                .env_clear()
                .env("GIT_NO_REPLACE_OBJECTS", "1")
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        fs::write(root.join("squeal.config.json"), CHECKS).unwrap();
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
        let pin = write(
            &writers,
            StoreKind::Main,
            Job::new("root", Priority::Edit, move |tx| {
                let root = root.to_str().unwrap();
                let id = ledger::register(tx, root, &format!("{root}/.git"), true, 1)?;
                let pin = consumers::open(
                    tx,
                    &Key::new(&id, "s", "main")?,
                    &Origin::Start { source: None },
                    &consumers::Facts::new(1, Harness::Codex),
                )?
                .consumer;
                tx.execute(
                    "INSERT INTO revisions VALUES(?,1,5,NULL,0,'watch','[]')",
                    [&id],
                )?;
                tx.execute("INSERT INTO meta VALUES(?,'0')", [format!("refined.{id}")])?;
                for path in ["b", "a"] {
                    tx.execute(
                        "INSERT INTO test_file_keys VALUES(?,'app',?,'K',1,'queued')",
                        (&id, path),
                    )?;
                }
                Ok(pin)
            }),
        );
        let target = surfaces::Target {
            consumer: pin.key().identity().clone(),
            generation: pin.generation().clone(),
        };
        write(
            &writers,
            StoreKind::Code,
            surfaces::seed_code(target.clone(), 1, CODE, COMMAND.into(), vec![]),
        );
        write(
            &writers,
            StoreKind::Lint,
            surfaces::seed_lint(target, 1, COMMAND.into()),
        );
        Self {
            pin,
            writers,
            env,
            scratch,
            _guard: guard,
            _dir: dir,
        }
    }
    fn sql(&self, kind: StoreKind, sql: &str) {
        let sql = sql.replace("@id", &self.pin.key().identity().worktree_id);
        write(
            &self.writers,
            kind,
            Job::new("root", Priority::Edit, move |tx| tx.execute_batch(&sql)),
        )
    }
    fn inspect(&self, stopped: bool, check: impl FnOnce(&Facts, &Status, &Display)) {
        let ext = External::acquire(
            &self.scratch,
            &self.env,
            50,
            None,
            Presence::down(Down {
                stopped,
                ..Default::default()
            }),
            VtPattern::Node24_21,
            end(),
        )
        .unwrap();
        let policy = Policy::read(
            &self.env,
            &ext,
            &Sides {
                code: Some(CODE),
                lint: true,
                not_measured: vec![],
            },
        )
        .unwrap();
        let read = |tx: &Transaction<'_>| -> Result<_> {
            let status = ext.status(tx, &self.pin, None)?;
            let tests = test_news::read(tx, &self.pin, 50, None)?;
            let facts = stop_facts::read(
                tx,
                &policy,
                stop_facts::Inputs {
                    pin: &self.pin,
                    turn: 7,
                    harness: Harness::Codex,
                    endpoint: false,
                    external: &ext,
                    status: &status,
                    tests: &tests,
                    roots: &TempRoots::new::<&str>(&[]),
                    engine: None,
                },
            )?;
            Ok((facts, status))
        };
        let (mut facts, status) = writer::snapshot(&self.scratch, StoreKind::Main, read).unwrap();
        facts.probe_sides(&self.scratch, 50, COMMAND);
        assert!(facts.recheck_sides(&self.scratch, 50, COMMAND).unwrap());
        check(
            &facts,
            &status,
            &Display {
                command: &COMMAND.into(),
                zone: &UTC,
            },
        )
    }
}
fn report<'a>(facts: &'a Facts, news: bool) -> stop::Report<'a> {
    let event = Event::Stop {
        active: false,
        guarded: false,
    };
    let stop::Entry::Fast(mut fast) = stop::enter(Harness::Codex, &event, true, 7, 0, 0.) else {
        panic!()
    };
    let view = facts.view(None);
    let req = facts.required();
    assert!(matches!(
        fast.poll(500, &view, &req, &facts.fast),
        FastAction::PrepareNews { .. }
    ));
    let read = stop::FastRead {
        news,
        block_known: facts.fast.block_known,
        current_failure: facts.fast.current_failure,
        require_full: facts.fast.require_full,
        full_at_revision: facts.fast.full_at_revision,
        other_lint_failure: facts.fast.other_lint_failure,
        complexity_blocking: facts.fast.complexity_blocking,
        newly_over: facts.fast.newly_over,
        ..Default::default()
    };
    let FastAction::Speak(report) = fast.poll(500, &view, &req, &read) else {
        panic!()
    };
    report
}
fn waited<'a>(facts: &'a Facts, holds: u64) -> stop::Hold<'a> {
    let mut view = facts.view(None);
    view.idle = true;
    view.handoff_ms = Some(0);
    view.holds = holds;
    let req = facts.required();
    let mut slow = stop::Slow::begin(Harness::Codex, 0, 7, 1250., &req).unwrap();
    let mut action = slow.poll(0, &view, &req);
    if matches!(action, SlowAction::Pending(_)) {
        action = slow.poll(1250, &view, &req);
    }
    let SlowAction::TakeTurn(hold) = action else {
        panic!("{action:?}")
    };
    hold
}

#[test]
fn open_groups_use_their_own_order_wait_and_only_one_header() {
    let rig = Rig::new();
    rig.inspect(false, |facts, status, display| {
        let news = "SQUEAL · news".into();
        let r = report(facts, true);
        assert!(stop_text::fast(&r, facts, status, display, None).is_err());
        let fast = stop_text::fast(&r, facts, status, display, Some(&news)).unwrap();
        let expected = concat!(
            "Squeal policy checks puts the later group at stop and 1 later test file is not ",
            "current at revision 1: a. `'/path to/sq' run later --wait` runs them and waits for their results.\n",
            "Squeal policy checks puts the earlier group at stop and 1 earlier test file is not ",
            "current at revision 1: b. `'/path to/sq' run earlier --wait` runs them and waits for their results.\n\nSQUEAL · news"
        );
        assert_eq!(fast, expected);
        let hold = waited(facts, 1);
        let block = || stop_text::slow(&hold, facts, status, display, &[]).unwrap();
        let text = block().finish(None);
        let (reason, tail) = text.as_str().unwrap().split_once("\n\n").unwrap();
        assert_eq!(delivery::status(status, display).unwrap(), tail);
        let before = "after 1.3 s 1 later test file is still not current at revision 1: a. \
            They have not started: they run after the earlier group, which has 1 test file pending.";
        assert!(reason.contains(before));
        assert!(reason.contains("not yet listed the test files of revision 1, so new later test files are not counted."));
        assert!(reason.contains("last hold this turn: no later Stop in it waits for the later group and the earlier group"));
        assert_eq!(block().finish(Some((1, &news))), js![reason, "\n\n", news]);
        assert_eq!(block().finish(Some((2, &news))), text);
        assert!(!reason.contains(" start`"));
    });
    rig.sql(
        StoreKind::Main,
        "UPDATE test_file_keys SET pending='running' WHERE path='a'",
    );
    rig.inspect(false, |f, s, d| {
        let text = stop_text::slow(&waited(f, 0), f, s, d, &[])
            .unwrap()
            .finish(None);
        let text = text.as_str().unwrap();
        assert!(!text.contains("They have not started") && !text.contains("last hold this turn"));
    });
}

#[path = "stop_text/envelope.rs"]
mod envelope;
#[path = "stop_text/oracle.rs"]
mod oracle;
#[path = "stop_text/reasons.rs"]
mod reasons;
#[path = "stop_text/recorded.rs"]
mod recorded;
#[path = "stop_text/witness.rs"]
mod witness;
