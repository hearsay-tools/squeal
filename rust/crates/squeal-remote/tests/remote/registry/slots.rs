use super::*;
use squeal_remote::{lease::*, provider::MachineStatus};
fn clock(at: i64) -> LeaseClock<'static> {
    LeaseClock {
        now: at,
        here: "a",
        daemon_live: &|_| Liveness::Unknown,
    }
}
#[test]
fn live_cap_lowest_index_lowered_cap_and_uncapped() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let claim = |id: &str, cap, at| {
        db.claim_slot(
            SlotClaimant::new("pool", "repo", id, d.path()),
            clock(at),
            || {
                assert!(path.with_added_extension("lock").exists());
                cap
            },
        )
        .unwrap()
    };
    assert!(matches!(claim("w", None, 0), SlotClaim::Uncapped));
    for (i, id) in ["w", "x", "y"].into_iter().enumerate() {
        let SlotClaim::Held(m) = claim(id, Some(3), 1) else {
            panic!()
        };
        assert_eq!(m.slot_index, Some(i));
        assert!(is_slot(&m));
    }
    assert!(matches!(
        claim("z", Some(1), 2),
        SlotClaim::Full {
            leased: 3,
            max_leases: 1
        }
    ));
    let SlotClaim::Held(m) = claim("y", Some(1), 2) else {
        panic!()
    };
    assert_eq!(
        (m.slot_index, m.created_at, m.last_used_at),
        (Some(2), 1., 2.)
    );
    assert!(matches!(claim("x", None, 3), SlotClaim::Uncapped));
    let SlotClaim::Held(m) = claim("z", Some(3), 4) else {
        panic!()
    };
    assert_eq!(m.id, "slot:pool:1");
    let rows = db.read().machines;
    assert_eq!(
        slots_of(&rows, "pool", clock(4))
            .iter()
            .map(|m| m.slot_index.unwrap())
            .collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert!(
        slots_of(
            &rows,
            "pool",
            LeaseClock {
                daemon_live: &|_| Liveness::Absent,
                ..clock(4)
            }
        )
        .is_empty()
    );
    assert_eq!(
        slots_of(
            &rows,
            "pool",
            LeaseClock {
                daemon_live: &|_| Liveness::Alive,
                ..clock(LEASE_TTL_MS + 5)
            }
        )
        .len(),
        3
    );
    let foreign = LeaseClock {
        here: "b",
        daemon_live: &|_| panic!(),
        ..clock(LEASE_TTL_MS + 5)
    };
    assert!(slots_of(&rows, "pool", foreign).is_empty());
    assert!(
        with_defaults(&squeal_json::parse(&OLD.replace("agent37", "slot")).unwrap())
            .unwrap()
            .lease
            .is_none()
    );
}
#[test]
fn carried_slot_and_machine_renew_independently_release_together() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let c = clock(2);
    let owner = c.owner("w");
    let mut m = machine();
    m.lease.as_mut().unwrap().scope = "a".into();
    db.record(m.clone()).unwrap();
    let key = MachineKey::of(&m);
    db.claim_slot(SlotClaimant::new("p", "repo", "w", d.path()), c, || Some(1))
        .unwrap();
    let slot = SlotKey("slot:p:0");
    assert_eq!(
        db.renew_lease(key, owner, 7, Some(slot)).unwrap(),
        Renewal {
            machine: true,
            slot: true
        }
    );
    assert!(
        db.read()
            .machines
            .iter()
            .all(|m| m.lease.as_ref().unwrap().lease_seen_at == 7.)
    );
    assert_eq!(
        db.renew_lease(key, owner, 8, Some(SlotKey("gone")))
            .unwrap(),
        Renewal {
            machine: true,
            slot: false
        }
    );
    assert!(db.renew_slot(slot, owner, 9).unwrap());
    let other = LeaseOwner {
        scope: "other",
        ..owner
    };
    assert!(!db.renew_slot(slot, other, 10).unwrap());
    assert!(!db.release_slot(slot, other).unwrap());
    let result = db
        .release_lease(
            key,
            "w",
            clock(11),
            Release::Sleeping,
            KeepCap {
                keep: 0,
                keep_hours: 0.,
            },
            Some(slot),
        )
        .unwrap();
    assert!(result.slot);
    assert_eq!(result.released.unwrap().status, MachineStatus::Sleeping);
    assert_eq!(result.evicted[0].status, MachineStatus::Deleting);
    let rows = db.read().machines;
    assert_eq!(rows.len(), 1);
    assert!(rows[0].lease.is_none());
    assert_eq!(rows[0].detached_at, Some(11.));
}
