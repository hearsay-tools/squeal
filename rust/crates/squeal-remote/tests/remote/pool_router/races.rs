use super::{cloud::*, *};
use squeal_remote::{connect::Result, registry::lock};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

#[test]
fn exit_cancels_the_shared_lease_claim_waiting_for_a_registry_lock() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let path = registry_path(&env(d));
    Registry::new(&path).change(|_| {}).unwrap();
    let lock = lock::try_lock(&path.with_added_extension("lock"))
        .unwrap()
        .unwrap();
    let mut o = managed(d, "a");
    let (entered, started) = mpsc::channel();
    o.now = Arc::new(move || {
        let _ = entered.send(());
        1
    });
    let s = start(o);
    started.recv_timeout(Duration::from_secs(2)).unwrap(); // initial activity timestamp
    let worker = s.clone();
    let join = thread::spawn(move || worker.reach().is_err());
    started.recv_timeout(Duration::from_secs(2)).unwrap();
    s.begin_exit();
    let (tx, rx) = mpsc::channel();
    let exit = thread::spawn(move || tx.send(s.release()).unwrap());
    let result = rx.recv_timeout(Duration::from_secs(1));
    drop(lock);
    assert!(join.join().unwrap());
    exit.join().unwrap();
    result.unwrap().unwrap();
    assert!(calls(d).is_empty());
}
struct Slow {
    calls: AtomicUsize,
    hold: AtomicBool,
    done: AtomicBool,
}
impl SharedLane for Slow {
    fn busy(&self) -> Option<String> {
        None
    }
    fn sleep(&self, next: &mut dyn FnMut() -> Result<Option<String>>) -> Result<Option<String>> {
        self.calls.fetch_add(1, Ordering::AcqRel);
        until(|| !self.hold.load(Ordering::Acquire));
        let result = next();
        self.done.store(true, Ordering::Release);
        result
    }
}
#[test]
fn a_late_lease_loss_close_cannot_cross_the_next_wake() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut o = managed(d, "a");
    o.heartbeat = Duration::from_millis(10);
    let s = start(o);
    let lane = |hold| {
        Arc::new(Slow {
            calls: AtomicUsize::new(0),
            hold: AtomicBool::new(hold),
            done: AtomicBool::new(false),
        })
    };
    let first = lane(true);
    let second = lane(false);
    let _one = s.join(first.clone());
    let _two = s.join(second.clone());
    let id = s.reach().unwrap().machine_id;
    let path = registry_path(&env(d));
    let db = Registry::new(&path);
    db.change(|rows| rows[0].lease.as_mut().unwrap().worktree_id = "other".into())
        .unwrap();
    until(|| first.calls.load(Ordering::Acquire) == 1);
    db.change(|rows| rows[0].lease = None).unwrap();
    assert_eq!(s.reach().unwrap().machine_id, id);
    first.hold.store(false, Ordering::Release);
    until(|| first.done.load(Ordering::Acquire));
    assert_eq!(second.calls.load(Ordering::Acquire), 0);
    assert!(s.awake());
    s.release().unwrap();
}
#[test]
fn exit_waits_for_an_in_flight_removal_and_sleep_reports_busy() {
    use squeal_remote::{disk_check::DiskProbe, disk_recheck::DiskDecision};
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    flag(d, "slow-remove");
    let s = start(managed(d, "a"));
    let incarnation = s.reach_machine().unwrap().incarnation;
    let worker = s.clone();
    let join = thread::spawn(move || {
        worker.check_disk(incarnation, || {
            Ok(DiskProbe {
                median_ms: 100.,
                samples_ms: vec![],
            })
        })
    });
    until(|| calls(d).contains("worktree-removed"));
    assert!(
        matches!(s.sleep().unwrap(),SleepOutcome::Busy{reason,..} if reason.contains("removal"))
    );
    s.begin_exit();
    let wait = s.clone();
    let exit = thread::spawn(move || wait.release());
    assert!(!s.awake());
    flag(d, "resume");
    assert!(matches!(
        join.join().unwrap().unwrap(),
        DiskDecision::FreshMachine { .. }
    ));
    exit.join().unwrap().unwrap();
    assert!(rows(d).is_empty());
    assert_eq!(calls(d), "acquire a-0\nworktree-removed a-0\n");
}
#[test]
fn after_a_pause_the_registry_decides_even_when_the_local_share_is_awake() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let now = Arc::new(AtomicUsize::new(1));
    let clock = now.clone();
    let mut o = managed(d, "a");
    o.now = Arc::new(move || clock.load(Ordering::Acquire) as i64);
    o.lane.idle_sleep_minutes = Some(0.);
    let s = start(o);
    let first = s.reach().unwrap().machine_id;
    Registry::new(&registry_path(&env(d)))
        .change(|rows| {
            let l = rows[0].lease.as_mut().unwrap();
            l.scope = "elsewhere".into();
            l.lease_seen_at = 90_000.;
        })
        .unwrap();
    assert_eq!(s.reach().unwrap().machine_id, first);
    now.store(90_000, Ordering::Release);
    assert_ne!(s.reach().unwrap().machine_id, first);
    s.release().unwrap();
    assert_eq!(rows(d)[0].lease.as_ref().unwrap().scope, "elsewhere");
}
