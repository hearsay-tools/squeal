//! Native discovery and attribution through an isolated proc tree.
#![cfg(unix)]

mod common;

use common::TempDir;
use squeal_ps::model::discover::{discover, locked_again};
use squeal_ps::model::processes::attribute;
use squeal_ps::model::types::{ProcessOwner, PsPlaces};
use squeal_ps::model::work::{Phase, phase_on};
use squeal_ps::{ProcSource, PsSource};
use std::fs;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::Path;

fn process(base: &Path, pid: u32, parent: u32, name: &str, args: &[&str]) {
    let dir = base.join(format!("proc/{pid}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("stat"),
        format!("{pid} ({name}) S {parent} {}1", "0 ".repeat(17)),
    )
    .unwrap();
    fs::write(dir.join("cmdline"), args.join("\0")).unwrap();
}

fn fixture(base: &Path) -> (ProcSource, PsPlaces) {
    let source = ProcSource::new(base).with_runner(|_, _| None);
    let path = base.to_str().unwrap().to_owned();
    let places = PsPlaces {
        uid: f64::from(base.metadata().unwrap().uid()),
        home: path.clone(),
        user_config: String::new(),
        runtime_dir: Some(path.clone()),
        temp_dir: path,
        common_dir: None,
        checkouts_root: None,
        remote_machines: None,
    };
    (source, places)
}

#[test]
fn only_the_native_entry_and_absolute_operand_of_this_user() {
    let tmp = TempDir::new("argv");
    let base = tmp.path();
    let (source, mut places) = fixture(base);
    let dir = base.join("repo with spaces/.git");
    fs::create_dir_all(&dir).unwrap();
    let alias = base.join("alias");
    symlink(dir.parent().unwrap(), &alias).unwrap();
    let arg = format!("{}/.git/./", alias.display());
    let exe = "/install/versions/0.2.0-beta.2/bin/squeal";
    for flag in ["--serve-live", "--serve-live-inherited"] {
        process(base, 1, 0, "squeal", &[exe, flag, &arg]);
        process(base, 2, 0, "squeal", &["/bin/other-squeal", flag, &arg]);
        process(base, 3, 0, "node", &["node", "squeal", flag, &arg]);
        process(base, 4, 0, "squeal", &["node", exe, flag, &arg]);
        process(base, 5, 0, "squeal", &["squeal", flag, "relative/.git"]);
        process(base, 6, 0, "squeal", &["squeal", "status", flag, &arg]);
        process(base, 7, 0, "squeal", &["squeal", flag, &arg, "extra"]);
        process(base, 8, 0, "node", &[exe, flag, &arg]);
        let table = source.process_table(None, None).unwrap();
        let found = discover(&source, &table, &places, None);
        let [daemon] = found.daemons.as_slice() else {
            panic!("{:?}", found.daemons)
        };
        assert_eq!(daemon.row.pid, 1.0);
        assert_eq!(daemon.common_dir.as_deref(), dir.to_str());
        assert_eq!(daemon.root.as_deref(), dir.parent().unwrap().to_str());
        assert_eq!(daemon.version.as_deref(), Some("0.2.0-beta.2"));
        assert_eq!(daemon.holds_lock, None);
        assert_eq!(phase_on(&source)(daemon, None, 0.), Phase::Unknown);
        places.uid += 1.;
        assert!(discover(&source, &table, &places, None).daemons.is_empty());
        places.uid -= 1.;
    }
}

#[test]
fn bundle_version_when_the_executable_path_does_not_name_one() {
    let tmp = TempDir::new("bundle");
    let base = tmp.path();
    let (source, places) = fixture(base);
    let exe = base.join("bin/squeal");
    fs::create_dir(base.join("bin")).unwrap();
    process(
        base,
        1,
        0,
        "squeal",
        &[exe.to_str().unwrap(), "--serve-live", "/repo/.git"],
    );
    let table = source.process_table(None, None).unwrap();
    let version = || {
        discover(&source, &table, &places, None)
            .daemons
            .remove(0)
            .version
    };
    assert_eq!(version(), None);
    fs::write(base.join("bundle.json"), "not JSON").unwrap();
    assert_eq!(version(), None);
    fs::write(base.join("bundle.json"), r#"{"version":"0.2.0-beta.3"}"#).unwrap();
    assert_eq!(version().as_deref(), Some("0.2.0-beta.3"));
}

#[test]
fn open_is_not_held_and_a_second_sample_can_prove_the_inherited_flock() {
    let tmp = TempDir::new("lock");
    let base = tmp.path();
    let (source, places) = fixture(base);
    let common = base.join("repo/.git");
    let lock = common.join("squeal/daemon-lifetime.lock");
    fs::create_dir_all(lock.parent().unwrap()).unwrap();
    fs::File::create(&lock).unwrap();
    let common = common.to_str().unwrap();
    process(
        base,
        1,
        0,
        "squeal",
        &["squeal", "--serve-live-inherited", common],
    );
    let id = squeal_store::layout::clone_id_of(common);
    fs::create_dir(base.join("squeal")).unwrap();
    fs::File::create(base.join(format!("squeal/squeal-{id}.sock"))).unwrap();
    fs::create_dir_all(base.join("proc/1/fd")).unwrap();
    fs::create_dir_all(base.join("proc/1/fdinfo")).unwrap();
    symlink(&lock, base.join("proc/1/fd/4")).unwrap();
    let key = source.file_key(&lock).unwrap();
    let flock = format!("1: FLOCK ADVISORY WRITE 99 {key} 0 EOF");
    fs::write(base.join("proc/locks"), &flock).unwrap();
    let info = base.join("proc/1/fdinfo/4");
    fs::write(&info, "pos:\t0\n").unwrap();
    let table = source.process_table(None, None).unwrap();
    let locks = source.locks();
    let before = discover(&source, &table, &places, locks.as_deref());
    assert_eq!(before.daemons[0].lock_path.as_deref(), lock.to_str());
    assert_eq!(before.daemons[0].holds_lock, Some(false));
    assert_eq!(before.sockets[0].daemon_pid, None);
    fs::write(&info, format!("lock:\t{flock}\n")).unwrap();
    let after = locked_again(&source, &before, locks.as_deref(), locks.as_deref());
    assert_eq!(after.daemons[0].holds_lock, Some(true));
    assert_eq!(after.sockets[0].daemon_pid, Some(1.));
    assert_eq!(
        phase_on(&source)(&after.daemons[0], None, 0.),
        Phase::Serving
    );
}

#[test]
fn local_and_ssh_hosts_and_workers_belong_only_to_their_native_parent() {
    let tmp = TempDir::new("children");
    let base = tmp.path();
    let (source, _) = fixture(base);
    process(
        base,
        1,
        0,
        "squeal",
        &["squeal", "--serve-live", "/repo/.git"],
    );
    process(
        base,
        2,
        1,
        "node",
        &["node", "/dist/cli/runner-host.mjs", "--runner", "vitest"],
    );
    process(
        base,
        3,
        1,
        "ssh",
        &[
            "ssh",
            "test-host",
            "node cli.mjs runner-host /work --runner jest --tree",
        ],
    );
    process(
        base,
        4,
        2,
        "node",
        &["node", "/vitest/dist/workers/forks.js"],
    );
    process(base, 5, 4, "worker", &["worker"]);
    process(
        base,
        6,
        1,
        "pytest",
        &["pytest", "--basetemp=/tmp/t", "test.py"],
    );
    process(base, 7, 1, "git", &["git", "status"]);
    process(base, 8, 0, "node", &["node", "--test", "unrelated.js"]);
    process(
        base,
        9,
        0,
        "node",
        &["node", "squeal.mjs", "daemon", "/other"],
    );
    process(base, 10, 9, "node", &["node", "--test", "unmarked.js"]);
    let table = source.process_table(None, None).unwrap();
    let owners = [(1., true), (9., false)].map(|(pid, native)| ProcessOwner {
        pid,
        native,
        token: None,
        tiers: vec![],
    });
    let result = attribute(&source, &table, &owners);
    let hosts = result.hosts.unwrap();
    assert_eq!(hosts.len(), 2);
    assert!(hosts.iter().all(|h| h.daemon_pid == 1.));
    assert!(
        hosts
            .iter()
            .any(|h| h.pid == 2. && h.runner.as_deref() == Some("vitest") && h.target.is_none())
    );
    assert!(hosts.iter().any(|h| h.pid == 3.
        && h.target.as_deref() == Some("test-host")
        && h.runner.as_deref() == Some("jest")));
    let [vitest, pytest] = result.processes.as_slice() else {
        panic!("{:?}", result.processes)
    };
    assert_eq!(
        (vitest.pid, vitest.daemon_pid, vitest.runner.as_deref()),
        (4., 1., Some("vitest"))
    );
    assert_eq!(vitest.descendants, [5.]);
    assert_eq!(
        (pytest.pid, pytest.daemon_pid, pytest.runner.as_deref()),
        (6., 1., Some("pytest"))
    );
}
