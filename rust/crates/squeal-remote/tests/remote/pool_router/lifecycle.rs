use super::{cloud::*, *};
use squeal_remote::{disk_check::DiskProbe, disk_recheck::DiskDecision, provider::MachineStatus};
use std::{
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
    time::Duration,
};
use tempfile::tempdir;
#[test]
fn sleep_releases_to_a_second_tree_and_old_owner_cannot_release_it() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let a = start(managed(d, "a"));
    let b = start(managed(d, "b"));
    let id = a.reach().unwrap().machine_id;
    a.sleep().unwrap();
    assert!(rows(d)[0].lease.is_none());
    assert_eq!(b.reach().unwrap().machine_id, id);
    assert_ne!(a.reach().unwrap().machine_id, id);
    assert!(calls(d).contains("claimed a-0"));
    a.release().unwrap();
    assert!(!calls(d).contains("daemon-exit a-0"));
    b.release().unwrap();
    assert_eq!(calls(d).matches("daemon-exit a-0").count(), 1);
    assert_eq!(rows(d).len(), 1);
    assert!(calls(d).contains("unused"));
}
#[test]
fn wake_retargets_registry_and_only_proven_deletion_drops_the_record() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let s = start(managed(d, "a"));
    let id = s.reach().unwrap().machine_id;
    s.lost().unwrap();
    assert_eq!(s.reach().unwrap().ssh.destination, "moved");
    assert_eq!(rows(d)[0].destination, "moved");
    assert_eq!(rows(d)[0].ssh_args[0], "-4");
    s.sleep().unwrap();
    flag(d, "down");
    assert!(s.reach().is_err());
    assert_eq!(rows(d)[0].id, id);
    flag(d, "gone");
    assert!(s.reach().is_err());
    assert!(rows(d).is_empty());
    assert_ne!(s.reach().unwrap().machine_id, id);
    s.release().unwrap();
}
#[test]
fn idle_timer_respects_exec_tokens_and_notifies_once() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let mut o = managed(d, "a");
    o.lane.idle_sleep_minutes = Some(0.0005);
    let (tx, rx) = std::sync::mpsc::channel();
    o.idle_released = Arc::new(move |m| tx.send(m).unwrap());
    let s = start(o);
    s.exec_busy(&"a".into());
    s.exec_busy(&"b".into());
    s.reach().unwrap();
    assert!(
        matches!(s.sleep().unwrap(),SleepOutcome::Busy{reason,..} if reason==exec_busy_text(2))
    );
    s.exec_idle(&"a".into());
    assert!(rx.recv_timeout(Duration::from_millis(80)).is_err());
    assert!(s.awake());
    s.exec_idle(&"b".into());
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), 0.0005);
    assert_eq!(rows(d)[0].status, MachineStatus::Sleeping);
    s.release().unwrap();
    assert_eq!(calls(d), "acquire a-0\nsleep a-0\n");
}
#[derive(Default)]
struct Lane {
    busy: AtomicBool,
    closed: AtomicUsize,
}
impl SharedLane for Lane {
    fn busy(&self) -> Option<String> {
        self.busy.load(Ordering::Acquire).then(|| "running".into())
    }
    fn sleep(
        &self,
        next: &mut dyn FnMut() -> squeal_remote::connect::Result<Option<String>>,
    ) -> squeal_remote::connect::Result<Option<String>> {
        self.closed.fetch_add(1, Ordering::Release);
        next()
    }
}
#[test]
fn heartbeat_loss_closes_every_channel_at_first_free_activity_without_sleeping() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let mut o = managed(d, "a");
    o.heartbeat = Duration::from_millis(10);
    o.lane.idle_sleep_minutes = Some(0.002);
    let (tx, rx) = std::sync::mpsc::channel();
    o.idle_released = Arc::new(move |m| tx.send(m).unwrap());
    let s = start(o);
    let lane = Arc::new(Lane::default());
    let _join = s.join(lane.clone());
    lane.busy.store(true, Ordering::Release);
    let id = s.reach().unwrap().machine_id;
    let at = rows(d)[0].last_used_at;
    until(|| rows(d)[0].lease.as_ref().unwrap().lease_seen_at > at);
    Registry::new(&registry_path(&env(d)))
        .change(|r| r[0].lease.as_mut().unwrap().worktree_id = "other".into())
        .unwrap();
    until(|| !s.awake());
    assert_eq!(lane.closed.load(Ordering::Acquire), 0);
    lane.busy.store(false, Ordering::Release);
    s.activity();
    until(|| lane.closed.load(Ordering::Acquire) == 1);
    // Losing the lease is not a transport loss. No idle close or release
    // notification is ours to issue for this machine any more.
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    assert_eq!(lane.closed.load(Ordering::Acquire), 1);
    assert_ne!(s.reach().unwrap().machine_id, id);
    s.release().unwrap();
    assert!(!calls(d).contains("sleep"));
}
fn slow() -> Result<DiskProbe, String> {
    Ok(DiskProbe {
        median_ms: 80.,
        samples_ms: vec![],
    })
}
#[test]
fn fresh_disk_retry_spends_once_and_cached_refusal_rechecks_after_wake() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let s = start(managed(d, "a"));
    let m = s.reach_machine().unwrap();
    assert!(matches!(
        s.check_disk(m.incarnation, slow).unwrap(),
        DiskDecision::FreshMachine { .. }
    ));
    assert!(rows(d).is_empty());
    let n = s.reach_machine().unwrap();
    assert_ne!(m.id, n.id);
    assert!(matches!(
        s.check_disk(n.incarnation, slow).unwrap(),
        DiskDecision::Refused { kept: Some(_), .. }
    ));
    assert!(matches!(
        s.check_disk(n.incarnation, || panic!()).unwrap(),
        DiskDecision::Held(_)
    ));
    s.sleep().unwrap();
    let awake = s.reach_machine().unwrap();
    assert!(matches!(
        s.check_disk(awake.incarnation, slow).unwrap(),
        DiskDecision::Refused { .. }
    ));
    s.release().unwrap();
}
#[test]
fn failed_removal_exit_retries_only_through_a_fresh_deletion_claim() {
    for taken in [true, false] {
        let dir = tempdir().unwrap();
        let d = dir.path();
        let s = start(managed(d, "a"));
        flag(d, "fail");
        let m = s.reach_machine().unwrap();
        assert!(matches!(
            s.check_disk(m.incarnation, slow).unwrap(),
            DiskDecision::Refused { .. }
        ));
        s.sleep().unwrap();
        let b = start(managed(d, "b"));
        if taken {
            b.reach().unwrap();
        }
        s.release().unwrap();
        assert_eq!(
            calls(d).matches("worktree-removed").count(),
            if taken { 1 } else { 2 }
        );
        assert_eq!(
            rows(d)[0].status,
            if taken {
                MachineStatus::Awake
            } else {
                MachineStatus::Deleting
            }
        );
        b.release().unwrap();
    }
}
#[test]
fn begin_exit_interrupts_a_git_writer_waiting_for_a_run_but_keeps_local_reads() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    flag(d, "git");
    let s = start(managed(d, "a"));
    s.reach().unwrap();
    let _run = s.git_lease();
    let worker = s.clone();
    let join = thread::spawn(move || worker.refresh_git());
    until(|| calls(d).contains("read"));
    s.begin_exit();
    let _ = join.join().unwrap();
    s.refresh_git().unwrap();
    s.release().unwrap();
    assert_eq!(calls(d).matches("read").count(), 2);
    assert!(!calls(d).contains("write"));
}
#[test]
fn exit_aborts_acquisition_and_refuses_queued_work() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    flag(d, "block");
    let s = start(managed(d, "a"));
    let worker = s.clone();
    let join = thread::spawn(move || worker.reach().is_err());
    until(|| calls(d).contains("acquire"));
    s.release().unwrap();
    assert!(join.join().unwrap());
    assert!(s.serial_work::<()>(None, || panic!()).is_err());
    assert!(rows(d).is_empty());
}
