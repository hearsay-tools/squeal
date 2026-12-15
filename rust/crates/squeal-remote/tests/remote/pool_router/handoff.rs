use super::{cloud::*, *};
use squeal_remote::lease::{Claimant, LEASE_TTL_MS, LeaseClock, Liveness, group_of};
use std::{thread, time::Duration};

#[test]
fn claimed_acquire_cannot_publish_over_a_foreign_lease() {
    handoff(false, false);
}
#[test]
fn retained_wake_cannot_retarget_a_foreign_lease() {
    handoff(true, false);
}
#[test]
fn retained_gone_cannot_forget_a_foreign_lease() {
    handoff(true, true);
}
fn handoff(retained: bool, gone: bool) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let holder = |id| {
        let mut o = managed(d, id);
        o.heartbeat = Duration::from_millis(25);
        o.now = Arc::new(|| 1);
        start(o)
    };
    let a = holder("a");
    let id = a.reach().unwrap().machine_id;
    let s = if retained {
        a.sleep().unwrap();
        a
    } else {
        a.release().unwrap();
        holder("b")
    };
    flag(d, "gate");
    if gone {
        flag(d, "gone");
    }
    let w = s.clone();
    let reach = thread::spawn(move || w.reach());
    until(|| calls(d).contains("wake"));
    let db_path = registry_path(&env(d));
    let db = Registry::new(&db_path);
    let successor = db
        .claim_lease(
            Claimant {
                group: group_of(&rows(d)[0]),
                worktree_id: "other",
                worktree_root: &d.join("other"),
            },
            LeaseClock {
                here: "another-scope",
                now: LEASE_TTL_MS + 2,
                daemon_live: &|_| Liveness::Unknown,
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(successor.id, id);
    let snapshot = rows(d);
    let before = calls(d);
    flag(d, "resume");
    let result = reach.join().unwrap();
    let after = rows(d);
    s.release().unwrap();
    assert!(result.is_err());
    assert_eq!(after, snapshot);
    assert_eq!(rows(d), snapshot);
    assert_eq!(calls(d), before);
}
