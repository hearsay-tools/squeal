//! 032-369: a startup intent taken at Ready is stop evidence in Stats
//! (`intents`) until it resolves, whatever the outcome. Strict readers and
//! registrations never see it. Each cut runs inside the intent's own thread.
use super::tests::{Fixture, end};
use super::*;
use crate::launch::{Registration, Target, registration};
use squeal_keys::files::worktree_id;
use std::{
    fs,
    panic::{AssertUnwindSafe, catch_unwind},
};

impl Fixture {
    fn id(&self) -> String {
        worktree_id(self.settings.root.to_str().unwrap())
    }
    /// Stats' pending intents, as a stop reads them.
    fn pending(&self) -> Vec<String> {
        let stats = self.service.stats();
        stats["intents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
    /// What a strict reader (a hook, `start`, `run`) reads.
    fn strict(&self) -> Option<String> {
        registration(&self.service.stats(), &self.service.server, &self.id()).unwrap()
    }
    /// The Ready edge with one intent taken.
    fn take(&self, accepted: Instant) -> Intent {
        let mut taken = self.service.take_intents(|| vec![self.intent(accepted)]);
        assert_eq!(taken.len(), 1);
        taken.pop().unwrap()
    }
}

/// The take and the publication hold one registry lock: no Stats can be
/// served between the flip and the evidence.
#[test]
fn the_ready_take_publishes_under_the_registry_lock() {
    let f = Fixture::new();
    assert!(f.pending().is_empty());
    let taken = f.service.take_intents(|| {
        assert!(
            f.service.registry.try_lock().is_err(),
            "take outside the lock"
        );
        vec![f.intent(Instant::now())]
    });
    assert_eq!(f.pending(), vec![f.id()]);
    assert_eq!(f.stop_reads(), Target::Starting);
    assert_eq!(f.strict(), None);
    assert!(f.roots().is_empty(), "evidence is not a row");
    drop(taken);
    // An empty take publishes nothing.
    assert!(f.service.take_intents(Vec::new).is_empty());
    assert_eq!(f.pending(), vec![f.id()]);
}

/// Every cut reads Starting; once registered, the evidence is gone and the
/// real row is what a stop unregisters.
#[test]
fn every_cut_reads_starting_until_the_root_is_active() {
    let f = Fixture::new();
    let intent = f.take(Instant::now());
    let outcome = f.service.start_intent_cut(intent, &|_| {
        assert_eq!(f.stop_reads(), Target::Starting);
        assert_eq!(f.pending(), vec![f.id()]);
    });
    assert_eq!(outcome, Ok(Started::Registered));
    assert!(f.pending().is_empty());
    let active = f.strict().expect("registered");
    assert_eq!(
        f.stop_reads(),
        Target::Settled(Registration::Active(active))
    );
}

/// A held stop at the permission: Ineligible, evidence settled, Absent.
#[test]
fn an_ineligible_intent_settles_to_absent() {
    let f = Fixture::new();
    let intent = f.take(Instant::now());
    let outcome = f.service.start_intent_cut(intent, &|cut| {
        if cut == Cut::Permitted {
            f.hold();
        }
    });
    assert_eq!(outcome, Ok(Started::Ineligible));
    assert!(f.pending().is_empty());
    assert_eq!(f.stop_reads(), Target::Settled(Registration::Absent));
}

/// A normal registration wins at the permission. One row, the winner's,
/// with the evidence beside it until the intent skips; the winner is never
/// touched, and strict readers see it the whole time.
#[test]
fn a_real_registration_wins_and_the_evidence_never_duplicates_it() {
    let f = Fixture::new();
    let intent = f.take(Instant::now());
    let winner = std::cell::RefCell::new(None);
    let outcome = f.service.start_intent_cut(intent, &|cut| {
        if cut == Cut::Permitted {
            let reply = f.service.register(f.settings.clone(), None, end()).unwrap();
            let id = reply["registration"].as_str().map(str::to_owned);
            assert_eq!(f.roots(), vec![("active".to_owned(), id.clone())]);
            assert_eq!(f.strict(), id);
            assert_eq!(f.stop_reads(), Target::Starting);
            *winner.borrow_mut() = id;
        }
    });
    assert_eq!(outcome, Ok(Started::Skipped));
    let winner = winner.into_inner();
    assert_eq!(f.roots(), vec![("active".to_owned(), winner.clone())]);
    assert!(f.pending().is_empty());
    assert_eq!(
        f.stop_reads(),
        Target::Settled(Registration::Active(winner.unwrap()))
    );
}

/// Skipped before any work (expired, or the clone is stopping) settles too.
#[test]
fn skipped_intents_settle() {
    let f = Fixture::new();
    let intent = f.take(Instant::now() - INTENT_LIFETIME);
    assert_eq!(f.service.start_intent(intent), Ok(Started::Skipped));
    assert!(f.pending().is_empty());

    let intent = f.take(Instant::now());
    f.service.registry.lock().unwrap().stop();
    assert_eq!(f.service.start_intent(intent), Ok(Started::Skipped));
    assert!(f.pending().is_empty());
}

/// An attempt that unwinds still settles its evidence.
#[test]
fn an_unwinding_attempt_settles() {
    let f = Fixture::new();
    let intent = f.take(Instant::now());
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        f.service.start_intent_cut(intent, &|cut| {
            if cut == Cut::Permitted {
                panic!("cut");
            }
        })
    }));
    assert!(unwound.is_err());
    assert!(f.pending().is_empty());
    assert_eq!(f.stop_reads(), Target::Settled(Registration::Absent));
}

/// A refused attempt (its Preflight cannot read the root) settles too.
#[test]
fn a_refused_attempt_settles() {
    let f = Fixture::new();
    let intent = f.take(Instant::now());
    let (git, aside) = (
        f.settings.root.join(".git"),
        f.settings.root.join("git.aside"),
    );
    fs::rename(&git, &aside).unwrap();
    let outcome = f.service.start_intent(intent);
    fs::rename(&aside, &git).unwrap();
    assert!(outcome.is_err(), "{outcome:?}");
    assert!(f.pending().is_empty(), "{outcome:?}");
}

/// The worker thread never started: every taken intent is settled before
/// the error surfaces.
#[test]
fn a_failed_thread_start_settles_every_taken_intent() {
    let f = Fixture::new();
    let intent = f.take(Instant::now());
    assert_eq!(f.pending(), vec![f.id()]);
    let roots = vec![intent.settings.root.as_os_str().to_owned()];
    let failed: io::Result<()> = Err(io::Error::other("no thread"));
    assert!(settle_unstarted(&f.service, &roots, failed).is_err());
    assert!(f.pending().is_empty());
    // A started thread leaves the evidence to the attempt.
    let intent = f.take(Instant::now());
    assert!(settle_unstarted(&f.service, &roots, Ok(())).is_ok());
    assert_eq!(f.pending(), vec![f.id()]);
    drop(intent);
}

impl Fixture {
    /// Two taken intents: this root, then a second root beside it.
    fn take_two(&self) -> (Vec<Intent>, String) {
        let mut other = self.intent(Instant::now());
        other.settings.root = self.settings.root.with_file_name("other");
        let other_id = worktree_id(other.settings.root.to_str().unwrap());
        let taken = self
            .service
            .take_intents(|| vec![self.intent(Instant::now()), other]);
        assert_eq!(taken.len(), 2);
        let mut both = self.pending();
        both.sort();
        let mut want = vec![self.id(), other_id.clone()];
        want.sort();
        assert_eq!(both, want);
        (taken, other_id)
    }
}

/// The first of two taken intents unwinds: the batch still settles the
/// second, which it never reached. Nothing stays pending.
#[test]
fn an_unwinding_first_attempt_settles_the_whole_batch() {
    let f = Fixture::new();
    let (taken, _) = f.take_two();
    let attempts = std::cell::Cell::new(0);
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        run_batch(&f.service, taken, |service, intent| {
            attempts.set(attempts.get() + 1);
            let _ = service.start_intent_cut(intent, &|cut| {
                if cut == Cut::Permitted {
                    panic!("first attempt");
                }
            });
        });
    }));
    assert!(unwound.is_err());
    assert_eq!(attempts.get(), 1, "the second was never attempted");
    assert!(f.pending().is_empty(), "{:?}", f.pending());
    assert!(f.roots().is_empty());
}

/// Normal batches keep per-entry resolution: the first entry's evidence is
/// gone as soon as it resolves, while the second is still pending.
#[test]
fn each_entry_resolves_before_the_next_is_attempted() {
    let f = Fixture::new();
    let (taken, other_id) = f.take_two();
    let seen = std::cell::RefCell::new(vec![]);
    run_batch(&f.service, taken, |service, intent| {
        seen.borrow_mut().push(f.pending());
        let _ = service.start_intent(intent);
    });
    let seen = seen.into_inner();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1], vec![other_id], "the first resolved early");
    assert!(f.pending().is_empty());
    assert_eq!(f.roots().len(), 1, "the first root started");
}
