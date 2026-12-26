//! 032-384: tag 17 bind for a Pi or OpenCode root, and the exact pins of
//! tags 18 and 19. The Ready owner's own stop decision; an engine only under
//! the reservation; History never redirects to or from an engine.
use super::*;
use crate::{
    allocator,
    launch::ServerGuard,
    scratch::Scratch,
    service::faults::repo,
    socket::{BindPhase, Settings},
    writer::Writers,
};
use squeal_hooks::{Action, Event, Harness, Hook, Lifecycle, LifecycleReply, Origin, Prepare};
use squeal_keys::{digest::sha256_hex, files::worktree_id};
use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf, time::Duration};

const HELD: &str = r#"{"at":10,"tree":"old","untilStart":true}"#;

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
        let tmp = repo::repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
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
        Self {
            service,
            settings: crate::test_settings::settings(&root),
            writers: Some(writers),
            _guard: guard,
            _tmp: tmp,
        }
    }

    fn bind(&self, phase: BindPhase) -> Reply {
        self.bind_with(Harness::Pi, phase, &[])
    }

    /// From a terminal whose environment has these variables too.
    fn bind_with(&self, harness: Harness, phase: BindPhase, env: &[(&str, &str)]) -> Reply {
        let mut settings = self.settings.clone();
        settings
            .env
            .extend(env.iter().map(|(k, v)| (k.into(), v.into())));
        self.service.bind(settings, harness, phase, end())
    }

    fn engine(&self) -> Option<String> {
        let mut r = self.service.registry.lock().unwrap();
        r.engine(&self.settings.root, end())
            .unwrap()
            .map(|e| e.handle.incarnation().to_owned())
    }

    fn register(&self) -> String {
        let reply = self.service.register(self.settings.clone(), None, end());
        reply.unwrap()["registration"].as_str().unwrap().to_owned()
    }

    fn mark(&self) -> PathBuf {
        let s = &self.service.scratch;
        let digest = sha256_hex(&[
            s.clone_id().as_bytes(),
            b"\0",
            worktree_id(self.settings.root.to_str().unwrap()).as_bytes(),
        ]);
        s.socket()
            .unwrap()
            .with_file_name(format!("stop-{digest}.json"))
    }

    fn hold(&self) {
        hold(&self.mark());
    }

    fn open(&self, harness: Harness, target: &str) -> Reply {
        let origin = match harness {
            Harness::Pi => Origin::Start {
                source: Some("startup".into()),
            },
            _ => Origin::Register,
        };
        let hook = Hook {
            harness,
            session: harness.name().into(),
            agent: "main".into(),
            action: Lifecycle::Open {
                process: None,
                origin,
            },
        };
        let root = self.settings.root.clone();
        self.service.pinned_open(&root, target, &hook, end())
    }

    fn ping(&self, harness: Harness, epoch: &str) -> Reply {
        let hook = Hook {
            harness,
            session: harness.name().into(),
            agent: "main".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: None,
                started_ms: 1,
                process: None,
                command: "squeal".into(),
                skill: None,
                event: Event::Ping,
            })),
        };
        let root = self.settings.root.clone();
        HistoryAccess(&self.service).admit_js(&root, epoch, &hook, end())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.mark());
        self.service.registry.lock().unwrap().stop();
        repo::wait(|| {
            self.service.tick(Instant::now());
            self.service.registry.lock().unwrap().drained()
        });
        if let Some(writers) = self.writers.take() {
            writers.close().unwrap()
        }
    }
}

/// `squeal stop --until-start`'s mark at this path.
fn hold(path: &std::path::Path) {
    let temp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    fs::write(temp.path(), HELD).unwrap();
    temp.persist(path).unwrap();
}

fn history(reply: &Reply) -> String {
    let value = reply.as_ref().unwrap();
    assert!(value["registration"].is_null(), "{value:?}");
    let epoch = value["history"].as_str().unwrap().to_owned();
    assert!(epoch.starts_with('h') && epoch.len() == 33, "{epoch}");
    epoch
}

/// Negative control: no stop, the bind registers an engine.
#[test]
fn an_unstopped_bind_registers_an_engine() {
    let f = Fixture::new();
    let reply = f.bind(BindPhase::Prepare).unwrap();
    let id = reply["registration"].as_str().unwrap().to_owned();
    assert_eq!(f.engine(), Some(id));
    assert!(reply["history"].is_null());
}

/// A held stop: History only, no engine, for Open and Prepare alike.
#[test]
fn a_held_stop_binds_history_and_starts_no_engine() {
    let f = Fixture::new();
    f.hold();
    for phase in [BindPhase::Open, BindPhase::Prepare] {
        let first = history(&f.bind(phase));
        // The same slot again: the same epoch, never a second book.
        assert_eq!(history(&f.bind(phase)), first);
        assert_eq!(f.engine(), None);
    }
}

/// 032-986: the first session after the stop comes from one terminal, the next
/// ones from others. What changes a result still counts, as with an engine.
#[test]
fn every_terminal_binds_the_same_history_and_starts_the_engine_as_its_own() {
    use BindPhase::{End, Open, Prepare};
    let f = Fixture::new();
    f.hold();
    let first = history(&f.bind(Open));
    for (harness, phase, tab) in [
        (Harness::Pi, Open, "2"),
        (Harness::OpenCode, Open, "3"),
        (Harness::OpenCode, Prepare, "3"),
        (Harness::Pi, End, "2"),
    ] {
        let tab = ("TERM_SESSION_ID", tab);
        assert_eq!(history(&f.bind_with(harness, phase, &[tab])), first);
        let matters = f.bind_with(harness, phase, &[tab, ("CI", "true")]);
        assert_eq!(matters, Err(Refusal::Conflict));
    }
    assert_eq!(f.engine(), None);

    fs::remove_file(f.mark()).unwrap();
    let tab = [("TERM_SESSION_ID", "2")];
    let started = f.bind_with(Harness::Pi, Prepare, &tab).unwrap();
    assert_eq!(started["registration"].as_str(), f.engine().as_deref());
    let mut r = f.service.registry.lock().unwrap();
    let engine = r.engine(&f.settings.root, end()).unwrap().unwrap();
    assert_eq!(
        engine.settings.env[std::ffi::OsStr::new("TERM_SESSION_ID")],
        "2"
    );
}

/// Cleanup never decides a stop or registers validation.
#[test]
fn the_end_phase_never_registers_even_when_eligible() {
    let f = Fixture::new();
    history(&f.bind(BindPhase::End));
    assert_eq!(f.engine(), None);
}

/// An existing engine is returned as is, for every phase.
#[test]
fn an_existing_engine_is_the_binding_for_every_phase() {
    let f = Fixture::new();
    let id = f.register();
    for phase in [BindPhase::Open, BindPhase::Prepare, BindPhase::End] {
        assert_eq!(f.bind(phase).unwrap()["registration"], id.as_str());
    }
}

/// A held stop that lands under the reservation wins: no engine, nothing
/// stranded, and a later registration is not blocked.
#[test]
fn a_held_stop_at_the_effect_starts_nothing() {
    let f = Fixture::new();
    let path = f.mark();
    super::cut::RESERVED.set(Some(Box::new(move || hold(&path))));
    assert_eq!(f.bind(BindPhase::Prepare), Err(Refusal::Busy));
    assert_eq!(f.engine(), None);
    assert!(super::cut::RESERVED.take().is_none());
    fs::remove_file(f.mark()).unwrap();
    f.register();
}

/// Tag 18: only the exact epoch on this root. An engine is a conflict, never
/// a redirect; a missing slot is not registered; shell harnesses are invalid.
#[test]
fn history_hooks_need_the_exact_epoch_and_no_engine() {
    let f = Fixture::new();
    let other = format!("h{}", "0".repeat(32));
    assert_eq!(f.ping(Harness::Pi, &other), Err(Refusal::NotRegistered));
    f.hold();
    let epoch = history(&f.bind(BindPhase::Prepare));
    assert_eq!(f.ping(Harness::Pi, &other), Err(Refusal::Conflict));
    assert_eq!(f.ping(Harness::ClaudeCode, &epoch), Err(Refusal::Invalid));
    assert!(f.ping(Harness::Pi, &epoch).is_ok());
    fs::remove_file(f.mark()).unwrap();
    f.register();
    assert_eq!(f.ping(Harness::Pi, &epoch), Err(Refusal::Conflict));
}

/// Tag 19: a stale engine Open never lands on a successor on this server,
/// and a History Open needs that epoch and no engine.
#[test]
fn pinned_opens_refuse_stale_targets() {
    let f = Fixture::new();
    let old = f.register();
    let opened = f.open(Harness::OpenCode, &old).unwrap();
    assert!(matches!(
        LifecycleReply::decode(&opened),
        Ok(LifecycleReply::Opened(_))
    ));
    let root = f.settings.root.clone();
    f.service.unregister(&root, &old, end()).unwrap();
    let new = f.register();
    assert_ne!(old, new);
    assert_eq!(f.open(Harness::OpenCode, &old), Err(Refusal::Conflict));
    f.service.unregister(&root, &new, end()).unwrap();
    f.hold();
    let epoch = history(&f.bind(BindPhase::Open));
    assert_eq!(f.open(Harness::Pi, &new), Err(Refusal::Conflict));
    assert_eq!(
        f.open(Harness::Pi, &format!("h{}", "1".repeat(32))),
        Err(Refusal::Conflict)
    );
    assert_eq!(f.open(Harness::ClaudeCode, &epoch), Err(Refusal::Invalid));
    let opened = f.open(Harness::Pi, &epoch).unwrap();
    assert!(matches!(
        LifecycleReply::decode(&opened),
        Ok(LifecycleReply::Opened(_))
    ));
    assert_eq!(f.engine(), None);
}

#[path = "bind/lifetime.rs"]
mod lifetime;
#[path = "bind/turn_end.rs"]
mod turn_end;
#[path = "bind/wait.rs"]
mod wait;
