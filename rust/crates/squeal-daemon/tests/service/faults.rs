//! Deterministic cuts: no racing a real wall-clock retirement against sleep.
use super::*;
use crate::socket::Settings;
use crate::writer::{Job, Priority};
use std::sync::mpsc;
#[path = "repo.rs"]
mod repo;
use repo::{repo, wait};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(8)
}
struct Fixture {
    service: Service,
    settings: Settings,
    writers: Option<Writers>,
    _guard: ServerGuard,
    _tmp: tempfile::TempDir,
}
impl Fixture {
    fn new() -> Self {
        let tmp = repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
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
        )
        .unwrap();
        let settings = Settings {
            root,
            home: "/tmp".into(),
            git: "/usr/bin/git".into(),
            node: "/usr/bin/true".into(),
            bundle: "/usr/bin/true".into(),
            env: [
                ("PATH".into(), "/usr/bin:/bin".into()),
                ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
            ]
            .into(),
        };
        Self {
            service,
            settings,
            writers: Some(writers),
            _guard: guard,
            _tmp: tmp,
        }
    }
    fn register(&self) -> String {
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
        tx
    }
    fn drain(&self) {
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
    let reply = s.pinned(&f.settings.root, &id, end(), |_| {
        s.unregister(&f.settings.root, &id, end()).unwrap();
        assert_ne!(id, f.register());
        Ok(object! {"registration"=>&id})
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
fn unused_retirement_precedes_the_empty_daemon_timeout() {
    let f = Fixture::new();
    let s = &f.service;
    f.register();
    s.tick(Instant::now() + Duration::from_secs(601));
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
