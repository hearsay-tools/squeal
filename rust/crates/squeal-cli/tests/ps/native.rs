//! The real child entries, including the launcher's already locked stdin.
use super::{Child, Command, Stdio, fs, number, run, start};
use squeal_daemon::scratch::Scratch;
use squeal_json::Value;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn command(home: &Path, root: &Path, exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home.join("run"))
        .env("SQUEAL_RUNNER_HOST", home.join("runner-host.mjs"));
    cmd
}

fn repo(home: &Path, name: &str) -> PathBuf {
    let root = home.join(name);
    fs::create_dir(&root).unwrap();
    let git = |args: &[&str]| {
        let out = run(command(home, &root, Path::new("git")).args(args));
        assert!(out.status.success(), "{out:?}");
    };
    git(&["init", "-q"]);
    fs::write(
        root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"node","include":["*.test.cjs"]}]}"#,
    )
    .unwrap();
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.org",
        "commit",
        "-qm",
        "init",
    ]);
    root
}

fn wait_for(daemon: &mut Daemon, file: &Path) {
    let end = Instant::now() + Duration::from_secs(15);
    while !file.exists() {
        assert_eq!(daemon.0.try_wait().unwrap(), None, "exited before {file:?}");
        assert!(Instant::now() < end, "did not create {file:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn native(home: &Path, bin: &Path, flag: &str) -> (Daemon, Scratch) {
    let root = repo(home, &format!("repo {flag}"));
    Scratch::ensure_live(&root).unwrap();
    let scratch = Scratch::open_live_in(&root, Some(home.join("run"))).unwrap();
    let stdin = if flag == "--serve-live-inherited" {
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .open(scratch.lifetime_lock().unwrap())
            .unwrap();
        lock.try_lock().unwrap();
        Stdio::from(lock)
    } else {
        Stdio::null()
    };
    let mut daemon = Daemon(start(
        command(home, &root, bin)
            .arg(flag)
            .arg(scratch.common_dir())
            .stdin(stdin),
    ));
    wait_for(&mut daemon, &scratch.socket().unwrap());
    (daemon, scratch)
}

fn daemon_row<'a>(snapshot: &'a Value, common: &Path, daemon: &Daemon) -> &'a Value {
    let repo = snapshot["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["commonDir"] == common.to_str().unwrap())
        .expect("daemon repository");
    let [row] = repo["daemons"].as_array().unwrap().as_slice() else {
        panic!("expected one daemon")
    };
    assert_eq!(number(&row["pid"]), f64::from(daemon.0.id()));
    assert_eq!(row["root"], common.parent().unwrap().to_str().unwrap());
    assert_eq!(row["state"], "serving");
    assert_eq!(row["phase"], "serving");
    row
}

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir_in(fs::canonicalize("/tmp").unwrap()).unwrap();
    let bin = tmp
        .path()
        .join("Native Home/versions/0.2.0-beta.3/bin/squeal");
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    symlink(env!("CARGO_BIN_EXE_squeal"), &bin).unwrap();
    fs::create_dir(tmp.path().join("run")).unwrap();
    (tmp, bin)
}

fn snapshot(home: &Path, bin: &Path) -> Value {
    let output = run(command(home, home, bin).args(["ps", "--json"]));
    assert!(matches!(output.status.code(), Some(0 | 1)));
    squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap()
}

#[test]
fn native_clone_servers() {
    let (tmp, bin) = fixture();
    let home = tmp.path();
    let renamed = bin.with_file_name("squeal-beta");
    symlink(&bin, &renamed).unwrap();
    let servers = [
        native(home, &bin, "--serve-live"),
        native(home, &renamed, "--serve-live-inherited"),
    ];
    // A genuinely stale neighbor proves the nested runtime directory was inspected.
    let stale = home.join("run/squeal/squeal-0000000000000000.sock");
    drop(UnixListener::bind(&stale).unwrap());
    let snapshot = snapshot(home, &bin);
    let files = snapshot["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|f| f["path"] == stale.to_str().unwrap() && f["flag"] == "stale-socket")
    );
    for (daemon, scratch) in &servers {
        let row = daemon_row(&snapshot, scratch.common_dir(), daemon);
        assert_eq!(row["version"], "0.2.0-beta.3");
        assert_eq!(row["harness"], "native");
        assert_eq!(row["worktreeId"], Value::Null);
        // 032-1095: it serves no worktree yet, and that is known.
        assert!(row["worktrees"].as_array().unwrap().is_empty());
        assert_eq!(number(&row["work"]["pending"]), 0.0);
        let own = format!("daemon {} ", daemon.0.id());
        let unknown = snapshot["unknown"].as_array().unwrap();
        assert!(
            !unknown
                .iter()
                .any(|u| u["what"].as_str().unwrap().starts_with(&own)),
            "{unknown:?}"
        );
        assert!(number(&row["cpuPct"]) >= 0.0);
        assert!(number(&row["privateBytes"]) > 0.0);
        assert!(number(&row["startedAt"]) > 0.0);
        assert!(row["flags"].as_array().unwrap().is_empty());
        let socket = scratch.socket().unwrap();
        assert!(files.iter().all(|f| f["path"] != socket.to_str().unwrap()));
    }
    let root = servers[1].1.common_dir().parent().unwrap();
    let out = run(command(home, root, &bin).args(["ps", "--repo"]));
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains(&servers[1].1.clone_id()[..8]));
    assert!(text.contains(&format!("{} (this repository) · 1 daemon", root.display())));
    assert!(
        text.lines()
            .any(|l| l.contains("serving") && l.contains(" none      0.2.0-beta.3 native"))
    );
}

/// Hooks start Squeal by the `current` link, which an update moves. The daemon
/// of the old version then ends.
#[test]
fn a_daemon_started_by_the_link_ends_when_another_version_is_chosen() {
    let tmp = tempfile::tempdir_in(fs::canonicalize("/tmp").unwrap()).unwrap();
    let home = tmp.path();
    fs::create_dir(home.join("run")).unwrap();
    for version in ["1", "2"] {
        let bin = home.join("versions").join(version).join("bin");
        fs::create_dir_all(&bin).unwrap();
        let real = Path::new(env!("CARGO_BIN_EXE_squeal"));
        let bin = bin.join("squeal");
        if fs::hard_link(real, &bin).is_err() {
            fs::copy(real, &bin).unwrap();
        }
    }
    let current = home.join("current");
    symlink("versions/1", &current).unwrap();
    let (mut daemon, _) = native(home, &current.join("bin/squeal"), "--serve-live");
    symlink("versions/2", home.join("next")).unwrap();
    fs::rename(home.join("next"), &current).unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    while daemon.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "it still runs");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn native_test_tree_alongside_a_legacy_daemon() {
    let (tmp, bin) = fixture();
    let home = tmp.path();
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist");
    let cache = home.join(".claude/plugins/cache/hearsay/squeal/0.1.812");
    fs::create_dir_all(&cache).unwrap();
    symlink(&dist, cache.join("dist")).unwrap();
    symlink(dist.join("cli/squeal.mjs"), home.join("runner-host.mjs")).unwrap();
    let legacy = repo(home, "legacy");
    let mut ts = Daemon(start(
        command(home, &legacy, Path::new("node"))
            .arg(cache.join("dist/cli/squeal.mjs"))
            .arg("daemon")
            .arg(&legacy),
    ));
    let id = squeal_store::layout::worktree_id_for(&legacy).unwrap();
    wait_for(&mut ts, &home.join(format!("run/squeal-{id}.sock")));

    let (mut server, scratch) = native(home, &bin, "--serve-live-inherited");
    let root = scratch.common_dir().parent().unwrap();
    // Keep a real node:test worker present across the sample. Its parent is the --test head.
    fs::write(root.join("busy.test.cjs"), r#"
        const fs = require('node:fs');
        fs.writeFileSync('../ready', String(process.ppid));
        const timer = setInterval(() => { if (!fs.existsSync('../ready')) clearInterval(timer) }, 50);
        setTimeout(() => clearInterval(timer), 30000).unref();
    "#).unwrap();
    let out = run(command(home, root, &bin).args(["run", "--fast"]));
    assert!(out.status.success(), "{out:?}");
    let ready = home.join("ready");
    wait_for(&mut server, &ready);
    let snapshot = snapshot(home, &bin);
    let pid: u32 = fs::read_to_string(&ready).unwrap().parse().unwrap();
    fs::remove_file(ready).unwrap();
    let old = daemon_row(&snapshot, &legacy.join(".git"), &ts);
    assert_eq!(old["version"], "0.1.812");
    assert_eq!(old["harness"], "claude");
    let row = daemon_row(&snapshot, scratch.common_dir(), &server);
    assert_eq!(row["version"], "0.2.0-beta.3");
    let [served] = row["worktrees"].as_array().unwrap().as_slice() else {
        panic!("{row:?}")
    };
    assert_eq!(served["root"], root.to_str().unwrap());
    assert!(number(&served["pending"]) + number(&served["running"]) >= 1.0);
    assert!(old.as_object().unwrap().get("worktrees").is_none());
    assert!(
        row["hosts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["runner"] == "node-test")
    );
    assert!(row["processes"].as_array().unwrap().iter().any(|p| {
        number(&p["pid"]) == f64::from(pid)
            && p["runner"] == "node-test"
            && number(&p["descendants"]["count"]) >= 1.0
    }));
}

#[test]
fn foreground_clone_server_without_listener_table() {
    let (tmp, bin) = fixture();
    let home = tmp.path();
    let root = repo(home, "foreground repo");
    Scratch::ensure_live(&root).unwrap();
    let scratch = Scratch::open_live_in(&root, Some(home.join("run"))).unwrap();
    let socket = scratch.socket().unwrap();
    let mut daemon = Daemon(start(command(home, &root, &bin).arg("daemon").arg(&root)));
    wait_for(&mut daemon, &socket);
    let mut ps = command(home, home, &bin);
    // Darwin needs env and ps on PATH, but has no listener table to begin with.
    #[cfg(target_os = "linux")]
    ps.env("PATH", "/nonexistent");
    let out = run(ps.args(["ps", "--json"]));
    let snapshot = squeal_json::parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
    let files = snapshot["files"].as_array().unwrap();
    assert!(
        files.iter().all(|f| f["path"] != socket.to_str().unwrap()),
        "{files:?}"
    );
    let row = daemon_row(&snapshot, scratch.common_dir(), &daemon);
    assert_eq!(row["version"], "0.2.0-beta.3");
    assert_eq!(row["harness"], "native");
    assert_eq!(row["worktreeId"], Value::Null);
}
mod slot;
