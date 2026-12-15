use super::{cloud::*, *};
use squeal_remote::provider::MachineStatus;
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    sync::Mutex,
    thread,
};

fn command(d: &Path, id: &str) -> ShareOptions {
    let mut o = managed(d, id);
    let root = d.join(id);
    fs::create_dir_all(&root).unwrap();
    o.env = Arc::new(
        WorktreeEnv::new(
            root,
            d.into(),
            d.into(),
            "/usr/bin/git".into(),
            None,
            env(d).vars().clone(),
        )
        .unwrap(),
    );
    o.lane.provider_config = squeal_json::parse(r#"{
        "node":"node", "cache":"cache", "timeoutMs":5000,
        "acquire":["/bin/sh","-c","echo $SQUEAL_WORKTREE_ID:allocated >> \"$HOME/calls\"; if test $SQUEAL_WORKTREE_ID = a; then while test -f \"$HOME/gate\"; do sleep 0.01; done; fi; echo '{\"v\":1,\"id\":\"box\",\"destination\":\"box\",\"sleepOnIdle\":true}'"],
        "release":["/bin/sh","-c","echo $SQUEAL_WORKTREE_ID:$SQUEAL_RELEASE_REASON >> \"$HOME/calls\""]
    }"#).unwrap().as_object().unwrap().clone();
    o
}

fn deny_writes(dir: &Path) {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o500)).unwrap();
    // Root can still write. Force a registry I/O error for that case too.
    match fs::write(dir.join("probe"), "") {
        Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied),
        Ok(()) => {
            fs::rename(dir, dir.with_extension("saved")).unwrap();
            fs::write(dir, "").unwrap();
        }
    }
}
fn restore(dir: &Path) {
    if dir.is_file() {
        fs::remove_file(dir).unwrap();
        fs::rename(dir.with_extension("saved"), dir).unwrap();
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
}

#[derive(Clone, Copy, PartialEq)]
enum Failure {
    None,
    Transient,
    UntilExit,
    Persistent,
}

#[test]
fn a_direct_collision_does_not_replace_the_registry() {
    publication(true, false, Failure::None);
}
#[test]
fn publication_failure_cannot_take_or_release_another_owners_machine() {
    publication(true, false, Failure::Transient);
}
#[test]
fn publication_failure_does_not_expose_an_unleased_machine() {
    publication(false, false, Failure::Transient);
}
#[test]
fn exit_reconciles_transient_publication_failure_once() {
    publication(false, true, Failure::Transient);
}
#[test]
fn exit_names_the_unresolved_allocation_after_persistent_failure() {
    publication(false, true, Failure::Persistent);
}

#[test]
fn exit_rechecks_for_a_collision_before_cleanup() {
    publication(true, true, Failure::Transient);
}
#[test]
fn late_recovery_at_release_keeps_the_pending_handle() {
    publication(false, false, Failure::UntilExit);
}

fn publication(collision: bool, exiting: bool, failure: Failure) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let registry = registry_path(&env(d));
    let parent = registry.parent().unwrap();
    let mut o = command(d, "a");
    let logs = Arc::new(Mutex::new(Vec::new()));
    let lines = logs.clone();
    let path = parent.to_owned();
    o.log = Arc::new(move |line| {
        lines.lock().unwrap().push(line.to_owned());
        if failure == Failure::Transient && line.contains("remote machines file not written") {
            restore(&path);
        }
    });
    let a = share_machine(o).unwrap();
    flag(d, "gate");
    let worker = a.clone();
    let reach = thread::spawn(move || worker.reach());
    until(|| calls(d) == "a:allocated\n");
    let b = collision.then(|| {
        let b = share_machine(command(d, "b")).unwrap();
        assert_eq!(b.reach().unwrap().machine_id, "cmd:box");
        assert_eq!(rows(d)[0].lease.as_ref().unwrap().worktree_id, "b");
        b
    });
    let before = rows(d);
    let inode = b.as_ref().map(|_| fs::metadata(&registry).unwrap().ino());
    let exit = exiting.then(|| {
        let worker = a.clone();
        thread::spawn(move || worker.release())
    });
    if exiting {
        until(|| a.ending());
    }
    if failure != Failure::None {
        deny_writes(parent);
    }
    fs::remove_file(d.join("gate")).unwrap();
    let result = reach.join().unwrap();
    let awake = a.awake();
    assert!(a.current().is_none());
    if failure == Failure::UntilExit {
        let error = result.as_ref().err().unwrap().to_string();
        assert!(
            error.contains("cmd:box") && error.contains("unresolved"),
            "{error}"
        );
        assert_eq!(calls(d), "a:allocated\n");
        restore(parent);
    }
    if let Some(exit) = exit {
        exit.join().unwrap().unwrap();
    }
    a.release().unwrap();
    a.release().unwrap();
    restore(parent);
    let logs = logs.lock().unwrap();
    assert_eq!(
        failure != Failure::None,
        logs.iter()
            .any(|s| s.contains("remote machines file not written")),
        "{logs:?}"
    );
    assert!(
        result.is_err() && !awake,
        "reach succeeded: {}, awake: {awake}",
        result.is_ok()
    );
    if let Some(b) = b {
        assert_eq!(rows(d), before);
        assert_eq!(fs::metadata(&registry).unwrap().ino(), inode.unwrap());
        assert_eq!(calls(d), "a:allocated\nb:allocated\n");
        b.release().unwrap();
    } else if failure != Failure::Persistent {
        assert_eq!(calls(d), "a:allocated\na:daemon-exit\n");
        let after = rows(d);
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].id, "cmd:box");
        assert_eq!(after[0].status, MachineStatus::Detached);
        assert!(after[0].lease.is_none());
    } else {
        assert!(
            logs.iter()
                .any(|s| s.contains("cmd:box") && s.contains("unresolved")),
            "{logs:?}"
        );
        assert_eq!(calls(d), "a:allocated\n");
    }
}

#[test]
fn a_private_predecessor_becomes_the_only_shared_machine() {
    for id in ["old", "new"] {
        transition(id, false, None);
        transition(id, true, None);
    }
}

#[test]
fn a_successor_of_the_private_claim_is_not_replaced_or_released() {
    for id in ["old", "new"] {
        for collision in ["foreign", "deleting", "duplicate", "new-id"] {
            transition(id, true, Some(collision));
        }
    }
}

fn transition(id: &str, fail: bool, takeover: Option<&str>) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let options = || {
        let mut o = command(d, "a");
        o.lane.provider_config.insert("acquire", squeal_json::array!["/bin/sh", "-c", "echo alloc >> \"$HOME/calls\"; while test -f \"$HOME/gate\"; do sleep 0.01; done; cat \"$HOME/answer\""]);
        o.lane.provider_config.insert(
            "wake",
            squeal_json::array!["/bin/sh", "-c", "echo wake >> \"$HOME/calls\""],
        );
        o
    };
    let answer = |id: &str, shared: bool| {
        fs::write(
            d.join("answer"),
            format!(r#"{{"v":1,"id":"{id}","destination":"box","sleepOnIdle":{shared}}}"#),
        )
        .unwrap();
    };
    answer("old", false);
    let first = share_machine(options()).unwrap();
    assert_eq!(first.reach().unwrap().machine_id, "cmd:old");
    first.release().unwrap();
    answer(id, true);
    let path = registry_path(&env(d));
    let parent = path.parent().unwrap().to_owned();
    let mut o = options();
    o.log = Arc::new(move |line| {
        if line.contains("remote machines file not written") {
            restore(&parent);
        }
    });
    let second = share_machine(o).unwrap();
    flag(d, "gate");
    let reach = thread::spawn(move || (second.reach(), second));
    until(|| calls(d).matches("alloc").count() == 2);
    if let Some(collision) = takeover {
        Registry::new(&path)
            .change(|rows| match collision {
                "foreign" => rows[0].worktree_id = "b".into(),
                "deleting" => rows[0].status = MachineStatus::Deleting,
                "duplicate" => rows.push(rows[0].clone()),
                "new-id" => {
                    let mut b = rows[0].clone();
                    b.id = format!("cmd:{id}").into();
                    b.worktree_id = "b".into();
                    rows.push(b)
                }
                _ => unreachable!(),
            })
            .unwrap();
    }
    let before = rows(d);
    let log = calls(d);
    if fail {
        deny_writes(path.parent().unwrap());
    }
    fs::remove_file(d.join("gate")).unwrap();
    let (result, second) = reach.join().unwrap();
    assert_eq!(result.is_err(), fail);
    second.release().unwrap();
    if takeover.is_some() {
        assert_eq!(rows(d), before);
        assert_eq!(calls(d), log);
        return;
    }
    answer("unexpected", true);
    let third = share_machine(options()).unwrap();
    assert_eq!(
        third.reach().unwrap().machine_id,
        format!("cmd:{id}").as_str()
    );
    third.release().unwrap();
    assert_eq!(calls(d).matches("alloc").count(), 2);
    assert_eq!(calls(d).matches("wake").count(), 1);
    let after = rows(d);
    assert_eq!(after.len(), 1);
    if id == "old" {
        assert_eq!(after[0].created_at, before[0].created_at);
    }
    assert!(after[0].shareable() && after[0].lease.is_none());
    assert_eq!(after[0].status, MachineStatus::Detached);
}
