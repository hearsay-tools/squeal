//! 032-1224: orchestrators delete clones and worktrees all day. For a few
//! seconds the daemon of a deleted clone still runs, without a store to flush
//! or a lock to take. It holds up no switch: the updater asks it to end and
//! leaves it out. Only a clone that still exists somewhere refuses, by name.
//!
//! `cargo test --locked -p squeal-cli --test cli -- update::deleted --nocapture`
use super::{
    live::Repo,
    removed::{Clone, has_node, installed},
    *,
};
use std::{
    io::ErrorKind,
    process::Output,
    time::{Duration, Instant},
};

/// Rust and stable daemons leave a deleted clone within 10 s by themselves.
const LEAVES: Duration = Duration::from_secs(15);

fn delete(dir: &Path) {
    // The daemon can still make a file while the tree goes.
    let end = Instant::now() + Duration::from_secs(5);
    while fs::remove_dir_all(dir).is_err_and(|e| e.kind() != ErrorKind::NotFound) {
        assert!(Instant::now() < end, "{dir:?}");
    }
}

fn started<'a>(home: &'a Path, name: &str) -> Clone<'a> {
    let clone = Clone::at(home, name);
    ok(clone.cmd(&clone.main, BIN).arg("start"));
    clone
}

/// The PID that `report` lists for `path`.
fn pid(report: &str, path: &Path) -> u32 {
    let end = format!(": {}", path.display());
    let line = report.lines().find(|l| l.ends_with(&end));
    let line = line.unwrap_or_else(|| panic!("{path:?}: {report}"));
    let (_, rest) = line.split_once(" PID ").unwrap();
    rest.split_once(':').unwrap().0.parse().unwrap()
}

fn runs(pid: u32) -> bool {
    let ps = squeal_ps::host_source().unwrap();
    let pid = f64::from(pid);
    let table = ps.process_table(Some(&[pid]), None).unwrap();
    table
        .get(pid)
        .is_some_and(|row| row.state.as_ref().is_none_or(|s| s != "Z"))
}

fn ends(pid: u32) {
    let end = Instant::now() + LEAVES;
    while runs(pid) {
        assert!(Instant::now() < end, "PID {pid} stays");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn text(out: &Output) -> (String, String) {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (text(&out.stdout), text(&out.stderr))
}

fn listed(out: &Output, pid: u32, path: &Path) {
    let (stdout, stderr) = text(out);
    assert!(out.status.success(), "{stdout}{stderr}");
    let line = format!("PID {pid}: {} (deleted)\n", path.display());
    assert!(stdout.contains(&line), "{line}: {stdout}{stderr}");
}

#[test]
fn a_deleted_clone_holds_up_no_switch() {
    if !has_node() {
        return;
    }
    for args in [
        &["--check"][..],
        &["--rollback", "--check"],
        &["--yes"],
        &["--rollback", "--yes"],
    ] {
        let tmp = temp();
        let home = tmp.path();
        installed(home);
        fixture::release(home, "0.2.0");
        let kept = started(home, "kept clone");
        let gone = started(home, "deleted clone");
        let common = gone.main.join(".git");
        let old = pid(&kept.check(), &common);
        delete(&gone.main);
        let out = kept.update(args);
        listed(&out, old, &common);
        if args.contains(&"--check") {
            ends(old);
        } else {
            assert!(!runs(old), "{args:?} left PID {old}");
            assert!(!kept.check().contains("PID"));
        }
        assert!(!gone.main.exists(), "{args:?}");
    }
}

/// The installer leaves such a daemon alone: it ends by itself.
#[test]
fn a_deleted_clone_holds_up_no_installer() {
    if !has_node() {
        return;
    }
    for flag in ["--prerelease", "--rollback"] {
        let tmp = temp();
        let home = tmp.path();
        // The same version once more would stop nothing.
        if flag == "--rollback" {
            installed(home);
        } else {
            fixture::release(home, "0.2.0-beta.260");
        }
        let gone = started(home, "deleted clone");
        let old = pid(&gone.check(), &gone.main.join(".git"));
        delete(&gone.main);
        let out = isolated(home, "sh")
            .arg(root().join("install.sh"))
            .args([flag, "--yes"])
            .output()
            .unwrap();
        let (stdout, stderr) = text(&out);
        assert!(out.status.success(), "{flag}: {stdout}{stderr}");
        ends(old);
    }
}

#[test]
fn a_new_clone_at_the_path_is_not_the_deleted_one() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    installed(home);
    let old = started(home, "a clone");
    let common = old.main.join(".git");
    let daemon = pid(&old.check(), &common);
    delete(&old.main);
    let new = Clone::at(home, "a clone");
    let out = new.update(&["--rollback", "--yes"]);
    listed(&out, daemon, &common);
    assert!(!runs(daemon));
    assert!(!common.join("squeal").exists(), "it wrote to the new clone");
}

struct Stuck(u32);
impl Stuck {
    fn new(pid: u32) -> Self {
        assert!(signal("-STOP", pid).unwrap().success());
        Self(pid)
    }
}
impl Drop for Stuck {
    fn drop(&mut self) {
        let _ = signal("-CONT", self.0);
    }
}
fn signal(name: &str, pid: u32) -> std::io::Result<std::process::ExitStatus> {
    Command::new("kill").args([name, &pid.to_string()]).status()
}

/// A daemon that cannot answer ends later. It has no store to harm.
#[test]
fn a_deleted_clone_with_a_stuck_daemon_is_left_out() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    installed(home);
    let gone = started(home, "deleted clone");
    let common = gone.main.join(".git");
    let old = pid(&gone.check(), &common);
    let stuck = Stuck::new(old);
    delete(&gone.main);
    let out = gone.update(&["--rollback", "--yes"]);
    listed(&out, old, &common);
    let (stdout, _) = text(&out);
    assert!(stdout.contains("did not end"), "{stdout}");
    assert!(!home.join("native/current").is_symlink());
    drop(stuck);
    ends(old);
}

#[test]
fn a_deleted_linked_worktree_leaves_its_clone_to_the_switch() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    installed(home);
    let clone = started(home, "main tree");
    let gone = clone.linked("deleted tree");
    ok(clone.cmd(&gone, BIN).arg("start"));
    // Without `git worktree remove`: Git still lists it.
    delete(&gone);
    let report = clone.check();
    let daemon = pid(&report, &clone.main);
    assert_eq!(pid(&report, &gone), daemon, "{report}");
    let out = clone.update(&["--rollback", "--yes"]);
    assert!(out.status.success(), "{out:?}");
    assert!(!runs(daemon));
    let wal = clone.main.join(".git/squeal/store.sqlite-wal");
    assert!(!wal.exists() || wal.metadata().unwrap().len() == 0);
}

/// Its store still exists: the switch cannot leave it out, and says where.
#[test]
fn a_renamed_clone_refuses_with_both_paths() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    installed(home);
    let clone = started(home, "a clone");
    let common = clone.main.join(".git");
    let old = pid(&clone.check(), &common);
    let moved = home.join("its new place");
    fs::rename(&clone.main, &moved).unwrap();
    let out = clone.update(&["--rollback", "--yes"]);
    let (stdout, stderr) = text(&out);
    assert_eq!(out.status.code(), Some(1), "{stdout}{stderr}");
    for part in [format!("PID {old}"), common.display().to_string()] {
        assert!(stderr.contains(&part), "{part}: {stderr}");
    }
    assert!(stderr.contains(moved.to_str().unwrap()), "{stderr}");
    assert!(home.join("native/current").is_symlink());
    // It leaves by itself, and the same command works.
    ends(old);
    let out = clone.update(&["--rollback", "--yes"]);
    assert!(out.status.success(), "{out:?}");
}

/// The way from 0.1: one daemon for each worktree, one store process.
#[test]
fn stable_daemons_of_deleted_worktrees_and_clones_hold_up_no_switch() {
    if has_node() {
        for installer in [false, true] {
            stable_switch(installer);
        }
    }
}

/// An installed plugin, as a session runs it: the switch looks for these.
fn stable_plugin(home: &Path) -> std::path::PathBuf {
    let plugin = home.join("claude/plugins/cache/hearsay/squeal/0.1.812");
    fs::create_dir_all(plugin.parent().unwrap()).unwrap();
    // `-R` keeps the links to the file watcher that CI adds on macOS.
    ok(Command::new("cp")
        .arg("-R")
        .arg(root().join("plugins/claude-code"))
        .arg(&plugin));
    plugin
}

/// Unlinked locks alone do not prove that a clone was deleted. Its paused
/// daemon can still write while a store file has a name somewhere.
#[test]
#[cfg(target_os = "linux")]
fn a_stable_daemon_with_a_store_file_left_refuses_the_installer() {
    if !has_node() {
        return;
    }
    for folder_stays in [true, false] {
        let tmp = temp();
        let home = tmp.path();
        fixture::release(home, "0.2.0-beta.260");
        let plugin = stable_plugin(home);
        let repo = Repo::new(home, "a clone");
        ok(repo
            .cmd("node")
            .arg(plugin.join("dist/cli/squeal.mjs"))
            .arg("start"));
        let mut cmd = isolated(home, BIN);
        let daemon = pid(&ok(cmd.args(["update", "--check"])), &repo.root);
        let stuck = Stuck::new(daemon);
        let store = repo.root.join(".git/squeal");
        let away = home.join("away");
        fs::create_dir(&away).unwrap();
        for name in ["store.sqlite", "store.sqlite-wal", "store.sqlite-shm"] {
            fs::rename(store.join(name), away.join(name)).unwrap();
        }
        if folder_stays {
            for lock in fs::read_dir(store.join("locks")).unwrap() {
                let lock = lock.unwrap().path();
                fs::remove_file(&lock).unwrap();
                fs::write(&lock, "").unwrap();
            }
        } else {
            delete(&store);
        }
        let mut cmd = isolated(home, "sh");
        let out = cmd
            .arg(root().join("install.sh"))
            .args(["--prerelease", "--yes", "--claude-code"])
            .output()
            .unwrap();
        let (stdout, stderr) = text(&out);
        assert_eq!(out.status.code(), Some(1), "{stdout}{stderr}");
        assert!(
            stderr.contains(&format!("PID {daemon}: Squeal 0.1")),
            "{stderr}"
        );
        assert!(!home.join("native/current").is_symlink());
        delete(&repo.root);
        drop(stuck);
        ends(daemon);
    }
}

fn stable_switch(installer: bool) {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, if installer { "0.2.0-beta.260" } else { "0.2.0" });
    let plugin = stable_plugin(home);
    let kept = Repo::new(home, "kept clone");
    let gone = Repo::new(home, "deleted clone");
    let linked = ["deleted tree", "removed tree"].map(|name| {
        let root = home.join(name);
        ok(kept
            .cmd("git")
            .args(["worktree", "add", "--detach", "-q"])
            .arg(&root));
        fs::create_dir(root.join("node_modules")).unwrap();
        Repo { home, root }
    });
    for repo in [&linked[0], &linked[1], &kept, &gone] {
        ok(repo
            .cmd("node")
            .arg(plugin.join("dist/cli/squeal.mjs"))
            .arg("start"));
    }
    let check = || {
        let mut cmd = isolated(home, BIN);
        ok(cmd.args(["update", "--check"]))
    };
    let report = check();
    let old = [&linked[0], &linked[1], &gone].map(|repo| pid(&report, &repo.root));
    // Paused, it outlasts the time that the installer waits. macOS does not
    // show that its lock is unlinked, so there it only has to end in time.
    let paused = (installer && cfg!(target_os = "linux")).then(|| Stuck::new(old[2]));
    delete(&linked[0].root);
    ok(kept
        .cmd("git")
        .args(["worktree", "remove", "--force"])
        .arg(&linked[1].root));
    delete(&gone.root);
    let out = if installer {
        let mut cmd = isolated(home, "sh");
        cmd.arg(root().join("install.sh"))
            .args(["--prerelease", "--yes", "--claude-code"])
            .output()
    } else {
        isolated(home, BIN).args(["update", "--yes"]).output()
    };
    let out = out.unwrap();
    let (stdout, stderr) = text(&out);
    assert!(out.status.success(), "{installer}: {stdout}{stderr}");
    drop(paused);
    for pid in old {
        if installer {
            ends(pid);
        }
        // One that ended by itself before the switch looked is not in its list.
        assert!(!runs(pid), "PID {pid} still runs: {stdout}");
    }
    assert!(home.join("native/current").is_symlink());
    assert!(!check().contains("PID"));
}

/// The installer stopped the daemon of one clone and still waits for another
/// one. A clone that goes then has a store that nobody flushed.
#[test]
fn the_installer_refuses_beside_a_clone_that_goes_during_the_switch() {
    if !has_node() {
        return;
    }
    for moved in [true, false] {
        let tmp = temp();
        let home = tmp.path();
        fixture::release(home, "0.2.0-beta.260");
        let slow = Repo::new(home, "slow clone");
        let goes = Repo::new(home, "live clone");
        for repo in [&slow, &goes] {
            ok(repo
                .cmd("node")
                .arg(root().join("plugins/claude-code/dist/cli/squeal.mjs"))
                .arg("start"));
        }
        let mut cmd = isolated(home, BIN);
        let report = ok(cmd.args(["update", "--check"]));
        let waits = pid(&report, &slow.root);
        let ended = pid(&report, &goes.root);
        let stuck = Stuck::new(waits);
        let install = || {
            let mut cmd = isolated(home, "sh");
            cmd.arg(root().join("install.sh"))
                .args(["--prerelease", "--yes"])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        };
        let mut child = install();
        ends(ended);
        assert!(child.try_wait().unwrap().is_none(), "it did not wait");
        let new = home.join("its new place");
        if moved {
            fs::rename(&goes.root, &new).unwrap();
        } else {
            delete(&goes.root);
        }
        drop(stuck);
        let (stdout, stderr) = text(&child.wait_with_output().unwrap());
        assert!(
            !home.join("native/current").is_symlink(),
            "{stdout}{stderr}"
        );
        let place = [Some(&goes.root), moved.then_some(&new)];
        for place in place.into_iter().flatten() {
            let place = place.join(".git");
            assert!(
                stderr.contains(place.to_str().unwrap()),
                "{place:?}: {stdout}{stderr}"
            );
        }
        ends(waits);
        let (stdout, stderr) = text(&install().wait_with_output().unwrap());
        assert!(home.join("native/current").is_symlink(), "{stdout}{stderr}");
    }
}

/// While the switch waits for the daemon of a deleted clone, `change` happens
/// to a clone that its last look found alive, with a store nobody flushed.
fn late(change: impl FnOnce(&Path, &Path), now: Option<&str>) {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    installed(home);
    let gone = started(home, "deleted clone");
    let old = pid(&gone.check(), &gone.main.join(".git"));
    let live = started(home, "live clone");
    let common = live.main.join(".git");
    let daemon = pid(&live.check(), &common);
    // The switch asks them by PID, so it waits for the stuck one first.
    if daemon < old {
        return;
    }
    let stuck = Stuck::new(old);
    delete(&gone.main);
    // Keeps the last close of the daemon from flushing the store.
    let reader = rusqlite::Connection::open(common.join("squeal/store.sqlite")).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM worktrees;")
        .unwrap();
    let child = live
        .cmd(home, BIN)
        .args(["update", "--rollback", "--yes"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_secs(4));
    assert!(runs(child.id()), "it did not wait for the stuck daemon");
    change(&live.main, &home.join("its new place"));
    let out = child.wait_with_output().unwrap();
    let (stdout, stderr) = text(&out);
    assert_eq!(out.status.code(), Some(1), "{stdout}{stderr}");
    let places = [Some(common), now.map(|now| home.join(now).join(".git"))];
    for place in places.into_iter().flatten() {
        assert!(
            stderr.contains(place.to_str().unwrap()),
            "{place:?}: {stdout}{stderr}"
        );
    }
    assert!(home.join("native/current").is_symlink(), "it switched");
    drop(reader);
    drop(stuck);
    ends(old);
    ends(daemon);
    let out = live
        .cmd(home, BIN)
        .args(["update", "--rollback", "--yes"])
        .output();
    let out = out.unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn a_clone_renamed_during_the_switch_refuses_it() {
    late(
        |main, new| fs::rename(main, new).unwrap(),
        Some("its new place"),
    );
}

#[test]
fn a_clone_replaced_during_the_switch_refuses_it() {
    late(
        |main, new| {
            fs::rename(main, new).unwrap();
            fs::create_dir_all(main.join(".git/squeal")).unwrap();
        },
        Some("its new place"),
    );
}

#[test]
fn a_clone_deleted_during_the_switch_refuses_it() {
    late(|main, _| delete(main), None);
}
