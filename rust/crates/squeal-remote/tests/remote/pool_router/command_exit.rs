use super::{cloud::*, *};
use squeal_remote::provider::MachineStatus;
use std::{fs, os::unix::fs::symlink};

fn command(d: &Path) -> ShareOptions {
    let root = d.join("parent/w");
    fs::create_dir_all(&root).unwrap();
    let mut o = managed(d, "a");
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
        "acquire":["/bin/sh","-c","echo created >> \"$HOME/calls\"; while test -f \"$HOME/gate\"; do sleep 0.01; done; echo '{\"v\":1,\"id\":\"box\",\"destination\":\"box\",\"state\":42}'"],
        "release":["/bin/sh","-c","echo \"$SQUEAL_RELEASE_REASON $SQUEAL_WORKTREE_ROOT $SQUEAL_MACHINE_ID $SQUEAL_MACHINE_STATE\" >> \"$HOME/calls\"; pwd -P >> \"$HOME/calls\""]
    }"#).unwrap().as_object().unwrap().clone();
    o
}

#[test]
fn removed_root_releases_in_temp_and_forgets_record() {
    missing_root(false);
}
#[test]
fn unknown_root_releases_in_temp_and_detaches() {
    missing_root(true);
}
fn missing_root(unknown: bool) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let s = share_machine(command(d)).unwrap();
    s.reach().unwrap();
    fs::rename(d.join("parent"), d.join("saved")).unwrap();
    let reason = if unknown {
        symlink("parent", d.join("parent")).unwrap(); // ELOOP even as root
        "daemon-exit"
    } else {
        "worktree-removed"
    };
    s.release().unwrap();
    assert_eq!(
        calls(d),
        format!(
            "created\n{reason} {} box 42\n{}\n",
            d.join("parent/w").display(),
            d.canonicalize().unwrap().display()
        )
    );
    if unknown {
        assert_eq!(rows(d)[0].status, MachineStatus::Detached);
    } else {
        assert!(rows(d).is_empty());
    }
}

#[test]
fn exit_drains_provisioning_and_releases_the_returned_machine_once() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let s = share_machine(command(d)).unwrap();
    flag(d, "gate");
    let worker = s.clone();
    let reach = std::thread::spawn(move || worker.reach());
    until(|| calls(d) == "created\n");
    let worker = s.clone();
    let exit = std::thread::spawn(move || worker.release());
    until(|| s.ending());
    fs::remove_file(d.join("gate")).unwrap();
    assert!(reach.join().unwrap().is_err());
    exit.join().unwrap().unwrap();
    s.release().unwrap();
    let root = d.join("parent/w");
    assert_eq!(
        calls(d),
        format!(
            "created\ndaemon-exit {} box 42\n{}\n",
            root.display(),
            root.canonicalize().unwrap().display()
        )
    );
    let machines = rows(d);
    assert_eq!(machines.len(), 1);
    assert_eq!(machines[0].id, "cmd:box");
    assert_eq!(machines[0].status, MachineStatus::Detached);
    assert!(machines[0].lease.is_none());
}
