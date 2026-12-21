//! Startup order and refusal without Node: slow resolution beside a sibling,
//! stop during resolution, a resolver error, a runtime closed meanwhile,
//! replacement and teardown. Negative witnesses: no ledger rows, no 393
//! serving time, an earlier running claim kept, no mark, no permit.
use super::*;
use crate::daemon::host_pool::thread::Health;
use crate::engine::{Repo, wait};
use std::io::ErrorKind;

/// Nothing of `root` reached the store or the host.
#[track_caller]
fn untouched(h: &Hosted, root: &Path) {
    assert_eq!(serving(&h.repo, root), None, "no serving witness");
    assert_eq!(ledger_rows(&h.repo, root), 0, "no ledger rows");
    assert!(
        h.dir.mark_path(&id(root)).metadata().is_err(),
        "no host mark"
    );
}

#[test]
fn slow_resolution_holds_only_its_root_and_submits_before_serving() {
    let repo = Repo::new();
    let peer = repo.linked();
    let h = Hosted::new(Store::dev(repo), "slow", 4);
    let main = h.repo.root.clone();
    h.gate.set(&peer, Step::Hold);
    let slow = h.start(&peer).unwrap();
    h.gate.holding(&peer);
    // A sibling starts, publishes and serves while the first still resolves.
    let fast = h.start(&main).unwrap();
    wait(|| fast.last().is_ok());
    assert!(serving(&h.repo, &main).is_some());
    assert_eq!(
        slow.last().unwrap_err().kind(),
        ErrorKind::WouldBlock,
        "no publication while resolving"
    );
    untouched(&h, &peer);
    assert_eq!(h.runtime.health(), Health::Running);

    let before = hp::wall_ms();
    h.gate.release(&peer);
    wait(|| slow.last().is_ok());
    let served: i64 = serving(&h.repo, &peer).unwrap().parse().unwrap();
    let resolved = h.gate.returned(&peer).unwrap();
    assert!(
        before <= resolved && resolved <= served,
        "{resolved} {served}"
    );
    assert!(ledger_rows(&h.repo, &peer) > 0);
    assert_eq!((h.gate.calls(&peer), h.gate.calls(&main)), (1, 1));

    assert!(!retire(&slow).failed);
    // The sibling survives the other's retirement.
    assert!(fast.status(false, end()).is_ok());
    assert!(!retire(&fast).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
fn stop_during_resolution_fences_without_starting_or_clearing_a_claim() {
    let h = Hosted::new(Store::live(), "stop", 4);
    let root = h.repo.root.clone();
    claim_running(&h.repo, &root);
    h.gate.set(&root, Step::Hold);
    let a = h.start(&root).unwrap();
    h.gate.holding(&root);
    let fences = h.repo.writer.stats().fences;
    a.stop();
    h.gate.release(&root);
    wait(|| a.finished());
    let exit = retire(&a);
    assert!(!exit.failed && !exit.cleanup_failed, "{exit:?}");
    assert!(!a.temp().exists());
    assert!(h.repo.writer.stats().fences > fences, "Main is fenced");
    untouched(&h, &root);
    assert_eq!(claim(&h.repo, &root).as_deref(), Some("running"));
    assert_eq!(h.gate.calls(&root), 1);
    assert_eq!(h.runtime.snapshot().tracked, 0, "nothing was submitted");
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
fn a_resolver_error_refuses_then_a_replacement_submits_once() {
    let h = Hosted::new(Store::live(), "error", 4);
    let root = h.repo.root.clone();
    claim_running(&h.repo, &root);
    h.gate.set(&root, Step::Fail);
    let bad = h.start(&root).unwrap();
    wait(|| bad.finished());
    untouched(&h, &root);
    assert_eq!(claim(&h.repo, &root).as_deref(), Some("running"));
    let exit = retire(&bad);
    assert!(exit.failed && !exit.cleanup_failed, "{exit:?}");
    assert_eq!(h.owners.quarantined(), 0);
    assert_eq!(h.runtime.snapshot().tracked, 0);

    // The successor resolves again, once, and serves.
    h.gate.set(&root, Step::Pass);
    let good = h.start(&root).unwrap();
    wait(|| good.last().is_ok());
    assert!(serving(&h.repo, &root).is_some());
    assert_eq!(h.gate.calls(&root), 2, "one call per registration");
    assert!(!retire(&good).failed);
    // A root that submitted owns its id again: the stale running claim is
    // its own to settle (the journal requeues it), unlike above.
    assert_ne!(claim(&h.repo, &root).as_deref(), Some("running"));
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
fn a_config_naming_another_worktree_is_refused() {
    let h = Hosted::new(Store::live(), "rename", 4);
    let root = h.repo.root.clone();
    claim_running(&h.repo, &root);
    h.gate.set(&root, Step::Rename);
    let bad = h.start(&root).unwrap();
    wait(|| bad.finished());
    untouched(&h, &root);
    assert!(h.dir.mark_path("another-worktree").metadata().is_err());
    assert_eq!(claim(&h.repo, &root).as_deref(), Some("running"));
    assert!(retire(&bad).failed);
    assert_eq!(h.runtime.snapshot().tracked, 0);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
fn a_runtime_closed_during_resolution_refuses_and_later_starts_fail_at_once() {
    let h = Hosted::new(Store::live(), "closed", 4);
    let root = h.repo.root.clone();
    claim_running(&h.repo, &root);
    h.gate.set(&root, Step::Hold);
    let a = h.start(&root).unwrap();
    h.gate.holding(&root);
    h.runtime.stop();
    h.gate.release(&root);
    wait(|| a.finished());
    untouched(&h, &root);
    assert_eq!(claim(&h.repo, &root).as_deref(), Some("running"));
    assert!(retire(&a).failed);
    // Refused before an admission or a thread: no handle at all.
    let calls = h.gate.calls(&root);
    let refused = h.start(&root).err().map(|e| e.kind());
    assert_eq!(refused, Some(ErrorKind::BrokenPipe));
    assert_eq!(h.gate.calls(&root), calls);
    assert_eq!(h.finish(), Health::Ended);
}

/// Control: the unhosted failed start still clears a running claim, so the
/// hosted rows above discriminate.
#[test]
fn control_an_unhosted_failed_start_clears_a_running_claim() {
    let repo = Store::live();
    let root = repo.root.clone();
    claim_running(&repo, &root);
    fs::write(root.join("squeal.config.json"), "not JSON").unwrap();
    let owners = Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        squeal_scheduler::capacity::Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap()),
        repo.temp(),
        Duration::from_secs(1),
    )
    .unwrap();
    let bad = owners.start(engine::settings(&root)).unwrap();
    wait(|| bad.finished());
    assert!(retire(&bad).failed);
    assert_eq!(claim(&repo, &root), None);
}

#[test]
fn teardown_gets_the_arc_back_while_an_owner_lives() {
    let h = Hosted::new(Store::live(), "teardown", 4);
    let root = h.repo.root.clone();
    let a = h.start(&root).unwrap();
    wait(|| a.last().is_ok());
    // An owner thread holds the pool, which holds the runtime: `try_unwrap`
    // gives the same `Arc` back instead of consuming it.
    let Hosted {
        repo,
        dir,
        runtime,
        owners,
        ..
    } = h;
    drop(owners);
    let Err(runtime) = Arc::try_unwrap(runtime) else {
        panic!("the live owner keeps it");
    };
    assert!(!retire(&a).failed);
    drop(a);
    let runtime = Arc::try_unwrap(runtime)
        .ok()
        .expect("released by retirement");
    assert_eq!(
        runtime.finish(Duration::from_secs(5)).ok(),
        Some(Health::Ended)
    );
    assert!(hp::busy_elsewhere(&dir, &[0, 1, 2, 3]).is_empty());
    drop(repo);
}
