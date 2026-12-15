use super::*;
use squeal_remote::{
    lease::{share::*, *},
    provider::{MachineStatus, SshTarget},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI64, Ordering::SeqCst},
        mpsc,
    },
    time::Duration,
};

#[derive(Default)]
struct Slot {
    lost: AtomicBool,
    carried: AtomicBool,
}
impl CarriedSlot for Slot {
    fn held(&self) -> Option<String> {
        (!self.lost.load(SeqCst)).then(|| "slot:p:1".into())
    }
    fn claim(&self, _: Option<&AtomicBool>) -> std::io::Result<bool> {
        Ok(false)
    }
    fn forget(&self) {
        self.lost.store(true, SeqCst);
    }
    fn carry(&self, on: bool) {
        self.carried.store(on, SeqCst);
    }
}
#[test]
fn lost_slot_lost_machine_and_a_suspended_share() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let mut m = machine();
    m.lease = None;
    db.record(m.clone()).unwrap();
    let clock = Arc::new(AtomicI64::new(1));
    let now = clock.clone();
    let slot = Arc::new(Slot::default());
    let (tx, rx) = mpsc::channel();
    let mut share = ShareLease::new(ShareOptions {
        registry: db,
        claimant: Claimant {
            group: group_of(&m),
            worktree_id: "w",
            worktree_root: d.path(),
        },
        scope: "here",
        cap: KeepCap {
            keep: 1,
            keep_hours: 0.,
        },
        daemon_live: &|_| Liveness::Unknown,
        heartbeat: Duration::from_millis(20),
        now: Arc::new(move || now.load(SeqCst)),
        slot: Some(slot.clone()),
        notify: Arc::new(move |e| tx.send(e).unwrap()),
    });
    let claimed = share.claim().unwrap().unwrap();
    assert!(share.confirmed(&claimed.id));
    assert!(slot.carried.load(SeqCst));
    let guard = lock::locked(
        &path.with_added_extension("lock"),
        Duration::from_secs(2),
        None,
    )
    .unwrap();
    clock.store(22, SeqCst);
    assert!(!share.confirmed(&claimed.id));
    assert!(share.holds(&claimed.id));
    share.drop_hold();
    assert!(share.held().is_none());
    share.hold(&claimed.id).unwrap();
    drop(guard);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        ShareEvent::SlotLost
    );
    assert!(slot.lost.load(SeqCst));
    db.change(|rows| rows[0].lease.as_mut().unwrap().scope = "other".into())
        .unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        ShareEvent::Lost("box".into())
    );
    assert!(!slot.carried.load(SeqCst));
    assert!(!share.holds(&claimed.id));
    assert!(share.claim_removal(&claimed.id).unwrap().is_none());
    db.change(|rows| rows[0].lease = None).unwrap();
    assert!(share.claim().unwrap().is_some());
    assert!(
        share
            .release(&claimed.id, Release::Sleeping)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        share.claim_removal(&claimed.id).unwrap().unwrap().status,
        MachineStatus::Deleting
    );
}
#[test]
fn acquired_keeps_creation_drops_only_owned_stale_and_retargets() {
    let mut old = machine();
    old.lease.as_mut().unwrap().scope = "here".into();
    let mut new = old.clone();
    new.id = "new".into();
    new.created_at = 10.;
    let mut rows = vec![old.clone()];
    recording_acquired(&mut rows, new.clone(), Some(&old));
    assert_eq!(rows, [new.clone()]);
    new.created_at = 20.;
    let mut stale = old.clone();
    stale.lease.as_mut().unwrap().scope = "other".into();
    rows.push(stale);
    recording_acquired(&mut rows, new.clone(), Some(&old));
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].created_at, 10.);
    let ssh = SshTarget {
        destination: "changed".into(),
        args: vec!["-v".into()],
        ..Default::default()
    };
    retargeting(&mut rows, MachineKey::of(&new), &ssh);
    assert_eq!(rows[1].destination, "changed");
    assert_eq!(rows[1].ssh_args, ["-v"]);
    forgetting_machine(&mut rows, MachineKey::of(&old));
    assert_eq!(rows.len(), 1);
}
#[test]
fn failed_and_timed_out_evictions_keep_claims() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let mut m = machine();
    m.status = MachineStatus::Deleting;
    db.record(m.clone()).unwrap();
    let rows = vec![m];
    let mut log = vec![];
    db.release_evicted(
        &rows,
        |_, _| Err("not reached".into()),
        |s| log.push(s.to_string()),
    );
    assert!(log[0].contains("left deleting"));
    assert_eq!(db.read().machines.len(), 1);
    let (tx, rx) = mpsc::channel();
    release_evicted_at_exit(
        &path,
        &rows,
        Duration::from_millis(50),
        move |_, stop| {
            while !stop.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            tx.send(()).unwrap();
            Ok(())
        },
        |s| log.push(s.to_string()),
    );
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(log[1].contains("not released within 0.05 s"));
    assert_eq!(db.read().machines.len(), 1);
    db.release_evicted(&rows, |_, _| Ok(()), |s| log.push(s.to_string()));
    assert!(db.read().machines.is_empty());
}
