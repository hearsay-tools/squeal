use squeal_remote::{admission::*, policy_remote::*};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

#[test]
fn policy_keeps_good_entries_and_prohibits_a_legacy_remote() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("squeal.config.json"),r#"{"requires":{"commands":{"*": ["git","-bad"],"src/**":[{"command":"foo","version":"-v"}]}},"remote":{"allowed":false,"alwaysLocal":["here/**"],"needsRepository":["git/**"],"setup":"../bad","ignoredInputs":"refuse"}}"#).unwrap();
    let loaded = squeal_policy::load_policy(d.path());
    assert_eq!(loaded.problems.len(), 2);
    let p = RemotePolicy::from(&loaded);
    assert!(!p.allowed && p.refuse_ignored && p.setup.is_none());
    assert!(p.always_local.matches("here/a") && p.needs_repository.matches("git/a"));
    assert_eq!(p.commands.names(), ["git", "foo"]);
}

#[test]
fn tokens_are_independent_and_unclaimed_grants_expire() {
    let pool = MachinePool::new(3, 2);
    let held = HostAdmission::new(pool.clone(), Duration::from_millis(100));
    let ask = |token: &str| AdmitAsk {
        token: Some(token.into()),
        want: 1.,
        least: 1.,
        kind: None,
    };
    for token in ["a", "b"] {
        assert_eq!(held.admit(&ask(token)).grant, 1.);
    }
    assert_eq!(held.admit(&ask("c")).grant, 0.);
    assert_eq!(
        held.admit(&AdmitAsk {
            kind: Some(PoolTierKind::Checkpoint),
            ..ask("c")
        })
        .grant,
        1.
    );
    let lease = held.claim(Some(&"c".into())).unwrap();
    assert_eq!(pool.used(), 3);
    let until = std::time::Instant::now() + Duration::from_secs(2);
    while pool.used() > 1 {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(held.claim(None).is_none());
    drop(lease);
    assert_eq!(pool.used(), 0);
}

#[test]
fn cancellation_returns_only_the_matching_late_grant() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let c = cancelled.clone();
    let count = Arc::new(AtomicUsize::new(0));
    let n = count.clone();
    let ask = ask_for(&[1, 2, 3], |_, grant| grant.min(2), false, "token".into());
    assert_eq!(
        (ask.want, ask.least, ask.kind),
        (2., 1., Some(PoolTierKind::Checkpoint))
    );
    let grant = remote_admission(
        Arc::new(move |a| {
            assert_eq!(a.token.as_ref().unwrap(), "token");
            c.store(true, SeqCst);
            n.fetch_add(1, SeqCst);
            Ok(AdmitAnswer {
                grant: a.want,
                refusal: None,
                failed: None,
            })
        }),
        ask,
        &AdmissionWait {
            cancel: cancelled,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(grant.is_none());
    assert_eq!(count.load(SeqCst), 2);
}
mod close;
mod concurrent;
mod daemon;
mod env_files;
mod grant;
mod lifecycle;
mod peer;
mod real;
mod reports;
mod sleep;

fn wide_minimum(kind: Option<PoolTierKind>) {
    let pool = MachinePool::new(3, 3);
    let host = HostAdmission::new(pool.clone(), Duration::from_secs(30));
    let wide = AdmitAsk {
        want: 4.,
        least: 4.,
        kind,
        token: None,
    };
    assert_eq!(
        host.admit(&AdmitAsk {
            want: 1.,
            least: 1.,
            ..Default::default()
        })
        .grant,
        1.
    );
    let other = host.claim(None).unwrap();
    assert_eq!(host.admit(&wide).grant, 0.);
    drop(other);
    assert_eq!(host.admit(&wide).grant, 3.);
    assert_eq!(host.claim(None).unwrap().grant(), 3);
    assert_eq!(pool.used(), 0);
}
#[test]
fn background_minimum_is_capped_at_permanent_width() {
    wide_minimum(None);
}
#[test]
fn checkpoint_minimum_is_capped_at_permanent_width() {
    wide_minimum(Some(PoolTierKind::Checkpoint));
}
