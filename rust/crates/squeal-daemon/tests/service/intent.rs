//! 032 D16: a start intent between its permission and its effect. Each cut
//! runs inside the intent's own thread, so no case races a wall clock.
use super::*;
use crate::{
    allocator,
    launch::ServerGuard,
    scratch::Scratch,
    service::faults::repo,
    socket::{INTENT_LIFETIME, Settings},
    writer::Writers,
};
use squeal_hooks::{Action, Event, Harness, Hook, Prepare};
use squeal_keys::{digest::sha256_hex, files::worktree_id};
use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf};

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

    fn intent(&self, accepted: Instant) -> Intent {
        let hook = Hook {
            harness: Harness::ClaudeCode,
            session: "session".into(),
            agent: "main".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: None,
                started_ms: 1,
                process: None,
                command: "squeal".into(),
                skill: None,
                event: Event::Start { source: None },
            })),
        };
        Intent::for_test(self.settings.clone(), hook, accepted)
    }

    fn start(&self, cut: impl Fn(Cut)) -> Result<Started, Refusal> {
        self.service
            .start_intent_cut(self.intent(Instant::now()), &cut)
    }

    /// The registry's root rows: phase and registration.
    fn roots(&self) -> Vec<(String, Option<String>)> {
        let (roots, ..) = self.service.registry.lock().unwrap().observations();
        roots
            .iter()
            .map(|r| {
                (
                    r["phase"].as_str().unwrap().to_owned(),
                    r["registration"].as_str().map(str::to_owned),
                )
            })
            .collect()
    }

    /// `squeal stop --until-start`'s mark for this worktree.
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
        let path = self.mark();
        let temp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
        fs::write(temp.path(), HELD).unwrap();
        temp.persist(path).unwrap();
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

#[test]
fn an_intent_with_no_competition_starts_the_root() {
    let f = Fixture::new();
    assert_eq!(f.start(|_| ()), Ok(Started::Registered));
    assert_eq!(f.roots().len(), 1);
    assert_eq!(f.roots()[0].0, "active");
}

/// A normal registration with equal settings lands after the permission.
/// It owns the root: the intent claims nothing and never retires it.
#[test]
fn a_competing_equal_registration_after_permission_wins_untouched() {
    let f = Fixture::new();
    let winner = std::cell::RefCell::new(None);
    let outcome = f.start(|cut| {
        if cut == Cut::Permitted {
            let reply = f.service.register(f.settings.clone(), None, end()).unwrap();
            *winner.borrow_mut() = reply["registration"].as_str().map(str::to_owned);
        }
    });
    assert_eq!(outcome, Ok(Started::Skipped));
    let winner = winner.into_inner();
    assert!(winner.is_some());
    assert_eq!(f.roots(), vec![("active".to_owned(), winner)]);
}

/// A held stop lands after the permission: no engine, not even briefly.
#[test]
fn a_held_stop_after_permission_starts_no_engine() {
    let f = Fixture::new();
    let outcome = f.start(|cut| {
        if cut == Cut::Permitted {
            f.hold();
        }
    });
    assert_eq!(outcome, Ok(Started::Ineligible));
    assert_eq!(f.roots(), vec![]);
}

/// The same under the intent's reservation, after the history drained: the
/// reservation is given back and a later registration is not blocked.
#[test]
fn a_held_stop_under_the_reservation_starts_nothing_and_strands_nothing() {
    let f = Fixture::new();
    let outcome = f.start(|cut| {
        if cut == Cut::Reserved {
            f.hold();
        }
    });
    assert_eq!(outcome, Ok(Started::Ineligible));
    assert_eq!(f.roots(), vec![]);
    assert!(f.service.register(f.settings.clone(), None, end()).is_ok());
}

/// The reservation excludes other registration changes until the effect.
#[test]
fn a_competing_registration_under_the_reservation_is_busy() {
    let f = Fixture::new();
    let outcome = f.start(|cut| {
        if cut == Cut::Reserved {
            assert_eq!(
                f.service.register(f.settings.clone(), None, end()),
                Err(Refusal::Busy)
            );
        }
    });
    assert_eq!(outcome, Ok(Started::Registered));
    assert_eq!(f.roots().len(), 1);
}

/// The intent's lifetime runs out between permission and effect.
#[test]
fn an_intent_expiring_under_the_reservation_starts_nothing() {
    let f = Fixture::new();
    let accepted = Instant::now() - INTENT_LIFETIME + Duration::from_millis(1500);
    let intent = f.intent(accepted);
    let outcome = f.service.start_intent_cut(intent, &|cut| {
        if cut == Cut::Reserved {
            std::thread::sleep(
                (accepted + INTENT_LIFETIME).saturating_duration_since(Instant::now()),
            );
        }
    });
    assert_eq!(outcome, Ok(Started::Ineligible));
    assert_eq!(f.roots(), vec![]);
}
