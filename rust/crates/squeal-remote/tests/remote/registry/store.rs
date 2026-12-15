use super::*;
use squeal_remote::{presence::machine_scope, provider::MachineStatus::*};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

#[test]
fn paths_read_errors_and_atomic_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    assert_eq!(
        machines_path(Some("relative".as_ref()), home),
        home.join(".local/state/squeal/remote-machines.json")
    );
    let path = machines_path(Some(home), home);
    assert_eq!(path, home.join("squeal/remote-machines.json"));
    let db = Registry::new(&path);
    assert!(db.read().problem.is_none());
    let mut a = machine();
    db.record(a.clone()).unwrap();
    let before = fs::File::open(&path).unwrap();
    let mut b = a.clone();
    b.worktree_id = "w2".into();
    db.record(b).unwrap();
    a.destination = "new".into();
    db.record(a).unwrap();
    let raw = fs::read_to_string(&path).unwrap();
    assert!(raw.starts_with("{\n  \"v\": 1,\n  \"machines\": [\n"));
    assert!(raw.ends_with("\n}\n") && raw.contains("\\ud800"));
    let stat = fs::metadata(&path).unwrap();
    assert_eq!(stat.mode() & 0o777, 0o600);
    assert_ne!(before.metadata().unwrap().ino(), stat.ino());
    let all = db.read().machines;
    assert_eq!(all[0].worktree_id, "w2");
    assert_eq!(all[1].destination, "new");
    db.forget(&all[0], Some("other"), false).unwrap();
    assert_eq!(db.read().machines.len(), 2);
    db.forget(&all[0], None, false).unwrap();
    let claimed = db.claim_for_use(&all[1], 99).unwrap().unwrap();
    assert_eq!(claimed.lease.unwrap().scope, machine_scope());
    db.update(
        &all[1],
        Patch {
            status: Some(Detached),
            detached_at: Some(100),
            ..Default::default()
        },
    )
    .unwrap();
    let read = db.read();
    assert_eq!(read.machines.len(), 1);
    assert!(read.machines[0].lease.is_none());
    fs::write(&path, "oops").unwrap();
    assert_eq!(
        db.read().problem.as_deref(),
        Some("is not a remote machines file")
    );
    db.record(machine()).unwrap();
    assert_eq!(db.read().machines.len(), 1);
}

#[test]
fn stale_takeover_live_owner_timeout_and_abort() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry");
    let lock = path.with_extension("lock");
    let db = Registry::new(&path);
    fs::write(&lock, "").unwrap();
    assert!(lock::try_lock(&lock).unwrap().is_none());
    let age = || {
        fs::File::open(&lock)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap()
    };
    age();
    db.record(machine()).unwrap();
    fs::write(&lock, "999999999 gone\n").unwrap();
    db.record(machine()).unwrap();
    let guard = lock::try_lock(&lock).unwrap().unwrap();
    age();
    assert!(lock::try_lock(&lock).unwrap().is_none());
    assert_eq!(
        lock::locked(&lock, Duration::ZERO, None)
            .err()
            .unwrap()
            .kind(),
        std::io::ErrorKind::TimedOut
    );
    let cancel = AtomicBool::new(true);
    assert_eq!(
        db.cancellable(&cancel)
            .change(|_| panic!())
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::Interrupted
    );
    fs::write(&lock, "replacement").unwrap();
    drop(guard);
    assert_eq!(fs::read_to_string(&lock).unwrap(), "replacement");
}

#[test]
fn concurrent_writers_preserve_every_edit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry");
    let db = Registry::new(&path);
    std::thread::scope(|s| {
        for i in 0..8 {
            s.spawn(move || {
                let mut r = machine();
                r.worktree_id = i.to_string();
                db.record(r).unwrap();
            });
        }
    });
    assert_eq!(db.read().machines.len(), 8);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn verified_keys_and_dormant_reader() {
    use squeal_json::{array, object};
    use squeal_remote::{
        dormant::dormant_machine,
        pools::{LanePool, RemotePool, RemoteStack, WhenFull},
        remote_key::MachineCore,
        settings::{LaneStart, lane_of},
    };
    let lane = lane_of(&object! {"target"=>"foo","environmentMode"=>"remote-key"})
        .unwrap()
        .0;
    let mut pool = LanePool::legacy(&lane);
    pool.lane.provider_config = object! {"extras"=>array![object!{"b"=>2_i64,"a"=>1_i64}]}
        .as_object()
        .unwrap()
        .clone();
    assert_eq!(
        machine_record_meta_key("repo", &pool),
        "remote-machine:0ae15ed2df167eff:repo"
    );
    let mut meta = std::collections::HashMap::new();
    let mut core = MachineCore {
        node_version: "v26".into(),
        platform: "linux".into(),
        arch: "x64".into(),
    };
    record_verified_machine("repo", &pool, &core, 11, |k, v| meta.insert(k, v));
    assert_eq!(
        meta.values().next().unwrap(),
        r#"{"nodeVersion":"v26","platform":"linux","arch":"x64","at":11}"#
    );
    pool.lane.provider_config = object! {"extras"=>array![object!{"a"=>1_i64,"b"=>2_i64}]}
        .as_object()
        .unwrap()
        .clone();
    let read = |k: &str| meta.get(k).cloned();
    assert_eq!(
        dormant_machine(Some(&verified_reader(read)), "repo", &pool),
        Some(core.clone())
    );
    for i in 0..5 {
        let mut changed = pool.clone();
        match i {
            0 => changed.lane.provider = "other".into(),
            1 => changed.lane.node = "v24".into(),
            2 => changed.lane.provider_config = Default::default(),
            3 => changed.lane.target = None,
            _ => changed.name = Some("new".into()),
        };
        assert_eq!(verified_reader(read)("repo", &changed), None);
    }
    for bad in [
        "not JSON",
        "{}",
        r#"{"nodeVersion":"x","platform":"y","arch":3,"at":1}"#,
    ] {
        assert_eq!(verified_reader(|_| Some(bad.into()))("repo", &pool), None);
    }
    pool.name = Some("eu".into());
    let mut missing = pool.clone();
    missing.name = Some("us".into());
    let stack = RemoteStack {
        pools: vec![
            RemotePool::Local {
                name: "here".into(),
                max_leases: None,
            },
            RemotePool::Remote(Box::new(missing)),
            RemotePool::Remote(Box::new(pool.clone())),
        ],
        start: LaneStart::OnDemand,
        when_full: WhenFull::Wait,
        list_when_dormant: false,
    };
    for at in [12, 13] {
        core.arch = format!("arm{at}");
        record_verified_machine("repo", &pool, &core, at, |k, v| meta.insert(k, v));
        let found = verified_machine("other", &stack, |k| meta.get(k).cloned()).unwrap();
        assert_eq!(
            (found.pool, found.machine, found.at),
            ("eu".to_owned(), core.clone(), at)
        );
    }
}
