use super::*;
use squeal_remote::{lease::*, provider::MachineStatus::*};
use std::{path::Path, process::Command};

fn now(at: i64) -> LeaseClock<'static> {
    LeaseClock {
        now: at,
        here: "here",
        daemon_live: &|_| Liveness::Unknown,
    }
}
fn free(id: &str) -> MachineRecord {
    let mut m = machine();
    m.id = id.into();
    m.lease = None;
    m
}
fn who(id: &str) -> Claimant<'_> {
    Claimant {
        worktree_id: id,
        worktree_root: Path::new("/w"),
        group: group_of_static(),
    }
}
fn group_of_static() -> MachineGroup<'static> {
    static ROW: std::sync::LazyLock<MachineRecord> = std::sync::LazyLock::new(machine);
    group_of(&ROW)
}
const ZERO: KeepCap = KeepCap {
    keep: 0,
    keep_hours: 0.,
};
#[test]
fn affinity_own_lease_newest_and_group_fences() {
    let a = free("a");
    let mut b = free("b");
    b.last_worktree_id = "other".into();
    b.last_used_at = 10.;
    let mut rows = vec![a, b];
    let pick = |rows: &[MachineRecord], id: &str| {
        pick_for_claim(rows, who(id), now(50)).map(|m| m.id.clone())
    };
    assert_eq!(
        pick(&rows, "w").as_ref().and_then(|s| s.as_str()),
        Some("a")
    );
    assert_eq!(
        pick(&rows, "x").as_ref().and_then(|s| s.as_str()),
        Some("b")
    );
    rows[1].lease = Some(who("w").lease(now(1)));
    assert_eq!(
        pick(&rows, "w").as_ref().and_then(|s| s.as_str()),
        Some("b")
    );
    rows[1].lease.as_mut().unwrap().scope = "there".into();
    assert_eq!(
        pick(&rows, "w").as_ref().and_then(|s| s.as_str()),
        Some("a")
    );
    for i in 0..5 {
        let mut r = free("bad");
        match i {
            0 => r.repository_key = "new".into(),
            1 => r.template = "new".into(),
            2 => r.pool = Some("pool".into()),
            3 => r.status = Deleting,
            _ => r.provider = "ssh".into(),
        };
        assert!(pick(&[r], "w").is_none());
    }
}
#[test]
fn scope_and_ttl_fence_renewal_and_release() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    db.record(free("a")).unwrap();
    let m = db.claim_lease(who("w"), now(1)).unwrap().unwrap();
    let key = MachineKey::of(&m);
    assert_eq!(
        (&m.status, m.last_used_at, m.worktree_root.as_str()),
        (&Awake, 1., Some("/w"))
    );
    let there = LeaseClock {
        here: "there",
        daemon_live: &|_| panic!(),
        ..now(1 + LEASE_TTL_MS)
    };
    assert!(db.claim_lease(who("w"), there).unwrap().is_none());
    let other = LeaseClock {
        now: there.now + 1,
        ..there
    };
    assert!(db.claim_lease(who("w"), other).unwrap().is_some());
    assert!(
        !db.renew_lease(key, now(1).owner("w"), 2, None)
            .unwrap()
            .machine
    );
    assert!(
        db.release_lease(key, "w", now(2), Release::Detached, ZERO, None)
            .unwrap()
            .released
            .is_none()
    );
    assert!(
        db.renew_lease(key, other.owner("w"), other.now + 1, None)
            .unwrap()
            .machine
    );
    db.change(|rows| rows[0].status = Deleting).unwrap();
    assert!(
        !db.renew_lease(key, other.owner("w"), other.now + 2, None)
            .unwrap()
            .machine
    );
}
#[test]
fn age_then_gone_then_least_recent_and_pool_caps() {
    let d = tempfile::tempdir().unwrap();
    let mut old = free("old");
    old.scope = Some("here".into());
    old.worktree_root = d.path().to_str().unwrap().into();
    old.detached_at = Some(500.);
    let mut gone = old.clone();
    gone.id = "gone".into();
    gone.worktree_root = d.path().join("missing").to_str().unwrap().into();
    gone.detached_at = Some(900.);
    let mut other = free("other");
    other.pool = Some("other".into());
    let rows = [old, free("aged"), gone, other];
    let cap = KeepCap {
        keep: 1,
        keep_hours: 1.,
    };
    let out = evictions(&rows, group_of_static(), cap, now(3_600_002));
    assert_eq!(
        out.iter()
            .map(|e| (e.record.id.as_str().unwrap(), e.why))
            .collect::<Vec<_>>(),
        [("aged", Why::Age), ("gone", Why::Keep)]
    );
    assert_eq!(evictions(&rows, group_of_static(), ZERO, now(10)).len(), 3);
}

#[test]
fn process_race_for_last_slot_and_machine() {
    const CHILD: &str = "SQUEAL_REGISTRY_RACE_CHILD";
    if let Some(path) = std::env::var_os(CHILD) {
        let db = Registry::new(Path::new(&path));
        let id = std::process::id().to_string();
        let slot = db
            .claim_slot(
                SlotClaimant::new("pool", "repo", &id, Path::new("/w")),
                now(1),
                || Some(1),
            )
            .unwrap();
        let held = db.claim_lease(who(&id), now(1)).unwrap().is_some();
        std::fs::write(
            db.path.with_added_extension(id),
            [matches!(slot, SlotClaim::Held(_)) as u8, held as u8],
        )
        .unwrap();
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("registry");
    Registry::new(&path).record(free("one")).unwrap();
    let guard = lock::try_lock(&path.with_added_extension("lock"))
        .unwrap()
        .unwrap();
    let mut children: Vec<_> = (0..4)
        .map(|_| {
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "registry::leases::process_race_for_last_slot_and_machine",
                ])
                .env(CHILD, &path)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    drop(guard);
    let mut wins = [0, 0];
    for c in &mut children {
        assert!(c.wait().unwrap().success());
        let result = std::fs::read(path.with_added_extension(c.id().to_string())).unwrap();
        for i in 0..2 {
            wins[i] += result[i];
        }
    }
    assert_eq!(wins, [1, 1]);
}

#[test]
fn late_heartbeat_uses_real_daemon_lock_and_corruption_is_unknown() {
    use std::{
        fs,
        io::{Read, Write},
        process::Stdio,
    };
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let common = root.join(".git");
    fs::create_dir_all(common.join("squeal/locks")).unwrap();
    let id = squeal_store::layout::worktree_id_for(root).unwrap();
    let lock = squeal_presence::lock_file_for(&common.to_string_lossy(), &id);
    let store = common.join("squeal/store.sqlite");
    let mut child=Command::new("python3").args(["-c",r#"
import sqlite3,sys
store,lock,wid=sys.argv[1:]
s=sqlite3.connect(store)
s.executescript('''pragma user_version=1;
create table meta(key,value);
create table worktrees(id,root,common_dir,is_main,registered_at,daemon_socket,daemon_started_at,daemon_heartbeat_at,daemon_heartbeat_interval_ms,daemon_version);''')
s.execute("insert into worktrees values(?, 'w', 'git', 1, 0, 'socket', 0, 1000, 5000, 'v')",(wid,))
s.commit();s.close()
l=sqlite3.connect(lock);l.execute('begin exclusive');print('!', flush=True);sys.stdin.read(1);l.close()
"#]).arg(&store).arg(&lock).arg(&id).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdout.take().unwrap().read_exact(&mut [0]).unwrap();
    let live = |root: &Path| recorded_daemon_liveness(root, 20_000);
    assert_eq!(recorded_daemon_liveness(root, 11_000), Liveness::Alive);
    assert_eq!(live(root), Liveness::Unknown);
    let mut lease = who("w").lease(now(1));
    lease.worktree_root = root.to_str().unwrap().into();
    let clock = LeaseClock {
        daemon_live: &live,
        ..now(1 + LEASE_TTL_MS)
    };
    assert!(!lease_expired(&lease, clock));
    assert!(lease_expired(
        &lease,
        LeaseClock {
            now: clock.now + 1,
            ..clock
        }
    ));
    child.stdin.take().unwrap().write_all(b"!").unwrap();
    assert!(child.wait().unwrap().success());
    assert!(lease_expired(&lease, clock));
    assert_eq!(live(root), Liveness::Absent);
    fs::write(store, "bad sqlite file").unwrap();
    assert_eq!(live(root), Liveness::Unknown);
}
