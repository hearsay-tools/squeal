//! Native discovery and attribution through an isolated proc tree and Darwin ps samples.
#![cfg(unix)]

mod common;

use common::TempDir;
use common::darwin::snapshot;
use squeal_ps::model::discover::{discover, locked_again};
use squeal_ps::model::types::PsPlaces;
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
    let tmp = TempDir::new("Native Home");
    let base = tmp.path();
    let (source, places) = fixture(base);
    let exe = base.join("bin/squeal");
    fs::create_dir(base.join("bin")).unwrap();
    symlink(std::env::current_exe().unwrap(), &exe).unwrap();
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
    let cmd = format!("{} --serve-live /repo/.git", exe.display());
    let darwin = common::darwin::native(places.uid, &cmd, None);
    let table = darwin.process_table(None, None).unwrap();
    let found = discover(&darwin, &table, &places, None);
    assert_eq!(found.daemons[0].version, version());
    assert_eq!(found.daemons[0].holds_lock, None);
    // These words are *not* a single executable in /proc.
    process(base, 1, 0, "squeal", &cmd.split(' ').collect::<Vec<_>>());
    let table = source.process_table(None, None).unwrap();
    assert!(discover(&source, &table, &places, None).daemons.is_empty());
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

#[path = "native/locks.rs"]
mod locks;

#[path = "native/hosts.rs"]
mod hosts;

#[test]
fn darwin_spaced_paths_keep_the_live_clone_socket() {
    let tmp = TempDir::new("darwin");
    let base = tmp.path();
    let (_, places) = fixture(base);
    let root = base.join("My  Repo");
    let common = root.join(".git");
    fs::create_dir_all(&common).unwrap();
    let id = squeal_store::layout::clone_id_of(common.to_str().unwrap());
    fs::create_dir(base.join("squeal")).unwrap();
    let socket = base.join(format!("squeal/squeal-{id}.sock"));
    fs::File::create(&socket).unwrap();
    fs::create_dir(common.join("squeal")).unwrap();
    let lock = fs::File::create(common.join("squeal/daemon-lifetime.lock")).unwrap();
    lock.try_lock().unwrap();
    let files = format!(
        "p42\nf4\ntREG\nn{}/squeal/daemon-lifetime.lock\nf5\ntunix\nn{}\n",
        common.display(),
        socket.display()
    );
    for exe in [
        "/tmp/Native Home/versions/0.2.0-beta.3/bin/squeal",
        "/tmp/Native - Home/versions/0.2.0-beta.3/bin/squeal",
        "/tmp/My daemon bundle/versions/0.2.0-beta.3/bin/squeal",
        "/tmp/My --serve-live -foo bundle/versions/0.2.0-beta.3/bin/squeal",
        "./bin/squeal",
        "bin/squeal-beta",
    ] {
        let version = exe.starts_with('/').then_some("0.2.0-beta.3");
        for (verb, arg, wait) in [
            ("--serve-live", common.display().to_string(), 30_000.),
            (
                "--serve-live-inherited",
                common.display().to_string(),
                30_000.,
            ),
            (
                "daemon",
                format!("{} --await-lock 123", root.display()),
                123.,
            ),
        ] {
            let cmd = format!("{exe} {verb} {arg}");
            let source = common::darwin::native(places.uid, &cmd, Some(files.clone()));
            let table = source.process_table(None, None).unwrap();
            let found = discover(&source, &table, &places, None);
            assert_eq!(found.sockets[0].daemon_pid, Some(42.), "{cmd}");
            let daemon = &found.daemons[0];
            assert!(daemon.is_native());
            let snapshot = snapshot(&source, &places);
            assert!(snapshot.files.is_empty(), "{:?}", snapshot.files);
            assert_eq!(daemon.script, exe);
            assert_eq!(daemon.worktree_id, None);
            assert_eq!(daemon.common_dir.as_deref(), common.to_str());
            assert_eq!(daemon.version.as_deref(), version);
            assert_eq!(daemon.lock_wait_ms, wait);
            assert_eq!(phase_on(&source)(daemon, None, 0.), Phase::Serving);
        }
    }
}

#[test]
fn foreground_resolves_the_clone_and_wait_from_proc() {
    let tmp = TempDir::new("foreground");
    let base = tmp.path();
    let (source, places) = fixture(base);
    let root = base.join("My Repo");
    let common = base.join("clone/.git");
    let linked = common.join("worktrees/linked");
    fs::create_dir_all(&linked).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(root.join(".git"), format!("gitdir: {}\n", linked.display())).unwrap();
    fs::write(linked.join("commondir"), "../..\n").unwrap();
    process(
        base,
        1,
        0,
        "squeal",
        &[
            "squeal",
            "daemon",
            root.to_str().unwrap(),
            "--await-lock",
            "456",
        ],
    );
    let table = source.process_table(None, None).unwrap();
    let found = discover(&source, &table, &places, None);
    assert_eq!(found.daemons.len(), 1);
    assert_eq!(found.daemons[0].common_dir.as_deref(), common.to_str());
    assert_eq!(found.daemons[0].lock_wait_ms, 456.);
}

#[test]
fn reject_wrappers_and_malformed_commands_on_both_sources() {
    let tmp = TempDir::new("reject");
    let base = tmp.path();
    let (source, places) = fixture(base);
    let root = base.to_str().unwrap();
    fs::create_dir(base.join(".git")).unwrap();
    for args in [
        vec!["node", "/tmp/bin/squeal", "--serve-live", "/repo/.git"],
        vec![
            "/usr/bin/node",
            "-e",
            "/tmp/bin/squeal",
            "--serve-live",
            "/repo/.git",
        ],
        vec!["/usr/bin/env", "squeal", "--serve-live", "/repo/.git"],
        vec!["bin/squeal-beta", "--serve-live-inherited", "/repo/.git"],
        vec!["sh", "-c", "/tmp/bin/squeal --serve-live /repo/.git"],
        vec!["/bin/sh", "-c", "/tmp/bin/squeal --serve-live /repo/.git"],
        vec![
            "/usr/bin/env",
            "/tmp/bin/squeal",
            "--serve-live",
            "/repo/.git",
        ],
        vec![
            "/usr/bin/env",
            "relative/bin/squeal",
            "--serve-live",
            "/repo/.git",
        ],
        vec!["squeal", "--serve-live", "relative/.git"],
        vec!["squeal", "--serve-live", "/repo/.git", "extra"],
        vec!["squeal", "--serve-live", "/repo/.git", "/other/.git"],
        vec!["squeal", "--serve-live-extra", "/repo/.git"],
        vec!["/bin/other-squeal", "--serve-live", "/repo/.git"],
        vec!["node", "/tmp/bin/squeal", "daemon", root],
        vec!["squeal", "daemon", root, "--await-lock", "3600001"],
        vec!["squeal", "daemon", root, "--await-lock", "x"],
        vec!["squeal", "daemon", root, "extra"],
    ] {
        process(base, 1, 0, "squeal", &args);
        let darwin = common::darwin::native(places.uid, &args.join(" "), None);
        for ps in [&source as &dyn PsSource, &darwin] {
            let table = ps.process_table(None, None).unwrap();
            assert_eq!(table.len(), 1);
            let found = discover(ps, &table, &places, None);
            assert!(
                !found.daemons.iter().any(|d| d.is_native()),
                "{:?} {args:?}",
                ps.platform()
            );
        }
    }
}
