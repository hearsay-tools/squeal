//! Deterministic cuts: no racing a real wall-clock retirement against sleep.
use super::*;
use crate::socket::Settings;
use crate::writer::{Job, Priority};
use std::sync::mpsc;
#[path = "fast/peer_clock.rs"]
pub(super) mod peer_clock;
#[path = "repo.rs"]
pub(super) mod repo;
use repo::{repo, wait};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(8)
}
pub(super) struct Fixture {
    pub service: Service,
    pub settings: Settings,
    writers: Option<Writers>,
    _guard: ServerGuard,
    _tmp: tempfile::TempDir,
}
impl Fixture {
    pub fn new() -> Self {
        let tmp = repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
        Self::start(tmp, scratch, guard)
    }
    fn start(tmp: tempfile::TempDir, scratch: Scratch, guard: ServerGuard) -> Self {
        let root = tmp.path().join("repo").canonicalize().unwrap();
        use std::os::unix::fs::DirBuilderExt;
        let temp = root.parent().unwrap().join("owners");
        fs::DirBuilder::new().mode(0o700).create(&temp).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let service = Service::new(
            &scratch,
            "test",
            temp,
            &writers,
            allocator::controls().unwrap(),
            Duration::from_secs(3),
        )
        .unwrap();
        let mut settings = crate::test_settings::settings(&root);
        // A live layout has no pool directory of its own.
        if scratch.is_live() {
            let run = root.parent().unwrap().join("run");
            fs::create_dir(&run).unwrap();
            settings.env.insert("XDG_RUNTIME_DIR".into(), run.into());
        }
        Self {
            service,
            settings,
            writers: Some(writers),
            _guard: guard,
            _tmp: tmp,
        }
    }
    pub fn register(&self) -> String {
        crate::late::told(&self.settings.root);
        self.service
            .register(self.settings.clone(), None, end())
            .unwrap()["registration"]
            .as_str()
            .unwrap()
            .into()
    }
    fn stall(&self) -> mpsc::SyncSender<()> {
        let (tx, rx) = mpsc::sync_channel(1);
        let (ready, start) = mpsc::sync_channel(1);
        let job = Job::new("stall", Priority::Edit, move |_| {
            ready.send(()).unwrap();
            rx.recv_timeout(Duration::from_secs(10)).unwrap();
            Ok(())
        });
        drop(self.service.writers[0].submit(job).unwrap());
        start.recv_timeout(Duration::from_secs(5)).unwrap();
        // What this thread sends next loses its reply, not its place.
        crate::writer::ANSWER_BY.set(Duration::ZERO);
        tx
    }
    pub fn drain(&self) {
        wait(|| {
            self.service.tick(Instant::now());
            self.service.registry.lock().unwrap().drained()
        });
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.service.registry.lock().unwrap().stop();
        self.drain();
        if let Some(writers) = self.writers.take() {
            writers.close().unwrap()
        }
    }
}

#[test]
fn timeout_retains_the_slot_and_temp_until_proven_exit() {
    let f = Fixture::new();
    let s = &f.service;
    let release = f.stall();
    let id = f.register();
    let temp = s.temp.join(format!("registration-{id}"));
    let result = s.unregister(
        &f.settings.root,
        &id,
        Instant::now() + Duration::from_millis(20),
    );
    assert_eq!(result, Err(Refusal::Unavailable));
    s.tick(Instant::now());
    assert_eq!(
        s.register(f.settings.clone(), None, end()),
        Err(Refusal::Busy)
    );
    assert!(temp.is_dir());
    assert_eq!(s.stats()["roots"][0]["registration"], id.as_str());
    release.send(()).unwrap();
    f.drain();
    assert!(!temp.exists());
    assert_ne!(id, f.register());
}
#[test]
fn shutdown_during_a_wait_wins_over_the_reserved_replacement() {
    let f = Fixture::new();
    let s = &f.service;
    let release = f.stall();
    let id = f.register();
    let mut next = f.settings.clone();
    next.home = "/".into();
    thread::scope(|scope| {
        let replacement = scope.spawn(|| s.register(next, Some(id), end()));
        wait(|| s.stats()["roots"][0]["phase"] == "retiring");
        s.dispatch(Request::Shutdown, end()).unwrap();
        assert!(!s.registry.lock().unwrap().drained());
        release.send(()).unwrap();
        assert_eq!(replacement.join().unwrap(), Err(Refusal::Unavailable));
    });
    assert!(s.registry.lock().unwrap().drained());
    assert_eq!(
        s.register(f.settings.clone(), None, end()),
        Err(Refusal::Unavailable)
    );
    assert!(fs::read_dir(&s.temp).unwrap().next().is_none());
}
#[test]
fn a_completed_snapshot_cannot_cross_the_publication_boundary() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let reply = s.pinned(&f.settings.root, &id, end(), |h| {
        let rendered =
            output::snapshot(&id, false, h.projected_status(true, end()).unwrap()).unwrap();
        assert_eq!(rendered["registration"], id.as_str());
        s.unregister(&f.settings.root, &id, end()).unwrap();
        assert_ne!(id, f.register());
        Ok(rendered)
    });
    assert_eq!(reply, Err(Refusal::Conflict));
}
#[test]
fn an_unproven_fence_ends_the_service_and_quarantines_even_a_finished_owner() {
    let mut f = Fixture::new();
    f.writers.take().unwrap().close().unwrap();
    let id = f.register();
    f.drain();
    let s = &f.service;
    assert!(s.registry.lock().unwrap().failed);
    assert_eq!(s.stats()["roots"][0]["phase"], "quarantined");
    assert_eq!(
        s.register(f.settings.clone(), None, end()),
        Err(Refusal::Unavailable)
    );
    let name = format!("registration-{id}");
    assert!(s.temp.join(&name).is_dir());
    // Leave the quarantine alone. Dispose of the entire private fixture at drop.
}
#[test]
fn stalled_start_uses_a_longer_bound_before_the_empty_daemon_timeout() {
    let f = Fixture::new();
    let s = &f.service;
    let release = f.stall();
    f.register();
    s.tick(Instant::now() + Duration::from_secs(601));
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
    s.tick(Instant::now() + Duration::from_secs(1801));
    assert_eq!(s.stats()["roots"][0]["phase"], "retiring");
    release.send(()).unwrap();
    f.drain();
    assert!(!s.registry.lock().unwrap().stopping);
    s.tick(Instant::now());
    s.tick(Instant::now() + Duration::from_secs(61));
    assert!(s.registry.lock().unwrap().stopping);
}
#[test]
fn equivalent_path_spelling_is_not_identical_session_input() {
    let f = Fixture::new();
    f.register();
    let mut different = f.settings.clone();
    different.home = "/tmp/.".into();
    assert_eq!(
        f.service.register(different, None, end()),
        Err(Refusal::Conflict)
    );
}

#[test]
fn invalid_replacement_cannot_retire_a_working_root() {
    let f = Fixture::new();
    let id = f.register();
    let mut invalid = f.settings.clone();
    invalid.git = invalid.root.join("tracked");
    assert_eq!(
        f.service.register(invalid, Some(id.clone()), end()),
        Err(Refusal::Invalid)
    );
    assert_eq!(id, f.register());
}

#[test]
#[ignore = "requires paired Node executables"]
fn inactivity_cannot_cancel_a_real_flight_or_its_pending_result() {
    let mut f = Fixture::new();
    let s = &f.service;
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let root = &f.settings.root;
    let policy = format!(
        r#"{{
        "baseline":{{"onStart":"lookup-then-run-missing"}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}
    }}"#
    );
    fs::write(root.join("squeal.config.json"), policy).unwrap();
    fs::write(
        root.join("gate.test.mjs"),
        r#"
        import test from 'node:test';
        import {tmpdir} from 'node:os';
        import {existsSync,writeFileSync} from 'node:fs';
        import {setTimeout} from 'node:timers/promises';
        test('gate', async () => {
          writeFileSync(tmpdir()+'/start','');
          const limit=Date.now()+15000;
          while (!existsSync(tmpdir()+'/go')) {
            if (Date.now()>limit) throw Error('gate');
            await setTimeout(10);
          }
        });
    "#,
    )
    .unwrap();
    repo::git(root, &["add", "."]);
    fs::create_dir(root.join("node_modules")).unwrap();
    f.settings.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    f.settings.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    let id = f.register();
    let dir = s.temp.join(format!("registration-{id}"));
    wait(|| dir.join("start").is_file());
    let at = Instant::now();
    let tick = |secs| s.tick(at + Duration::from_secs(secs));
    tick(0);
    assert_eq!(
        s.stats()["roots"][0]["observation"]["executing"].as_bool(),
        Some(true)
    );
    tick(601);
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
    let release = f.stall();
    fs::write(dir.join("go"), "").unwrap();
    wait(|| s.stats()["roots"][0]["observation"]["pending"].as_bool() == Some(true));
    assert_eq!(
        s.stats()["roots"][0]["observation"]["running"].as_bool(),
        Some(true)
    );
    tick(1300);
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
    release.send(()).unwrap();
    wait(|| s.stats()["roots"][0]["observation"]["quiet"].as_bool() == Some(true));
    tick(1301);
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
    tick(1910);
    f.drain();
    assert!(!dir.exists());
}

#[path = "hooks.rs"]
mod hooks_test;

#[path = "guarded_open.rs"]
mod guarded_open;

#[path = "../delivery/status.rs"]
mod status_queries;

#[test]
fn host_retirement_is_not_consumer_expiry() {
    assert_eq!(QUIET_AFTER, Duration::from_secs(120));
    assert_eq!(CONSUMER_EXPIRY, Duration::from_secs(3));
}
