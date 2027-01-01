mod cached;
mod waiting;

use super::*;
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use std::{
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant},
};

pub(super) struct Repo<'a> {
    pub(super) home: &'a Path,
    pub(super) root: PathBuf,
}
impl<'a> Repo<'a> {
    pub(super) fn new(home: &'a Path, name: &str) -> Self {
        let root = home.join(name);
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(
            root.join("squeal.config.json"),
            r#"{
            "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
            "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}
        }"#,
        )
        .unwrap();
        fs::write(
            root.join("a.test.mjs"),
            r#"import test from 'node:test';
            import {appendFileSync} from 'node:fs';
            test('cutover',()=>appendFileSync(new URL('../runs',import.meta.url),'1'));
        "#,
        )
        .unwrap();
        let repo = Self { home, root };
        ok(repo.cmd("git").args(["init", "-q"]));
        ok(repo
            .cmd("git")
            .args(["add", "a.test.mjs", "squeal.config.json"]));
        ok(repo.cmd("git").args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-qm",
            "fixture",
        ]));
        repo
    }
    pub(super) fn cmd(&self, bin: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut cmd = isolated(self.home, bin);
        cmd.current_dir(&self.root);
        cmd
    }
    // Only the tests with containers ask for it, and those are built on Linux alone.
    #[cfg(target_os = "linux")]
    pub(super) fn stable(&self) -> Command {
        self.ts()
    }
    /// The TypeScript program itself. Claude's bundle hands over to an
    /// installed native program (032-1170), which these cases also have.
    pub(super) fn ts(&self) -> Command {
        let mut cmd = self.cmd("node");
        cmd.arg("--disable-warning=ExperimentalWarning")
            .arg(root().join("plugins/pi/dist/cli/squeal.mjs"));
        cmd
    }
    fn pass(&self, cmd: &mut Command) {
        let status = ok(cmd.args(["status", "--json", "--wait", "20000", "a.test.mjs"]));
        assert_eq!(
            squeal_json::parse(&status).unwrap()["selection"]["result"],
            "pass",
            "{status}"
        );
        assert_eq!(fs::read_to_string(self.home.join("runs")).unwrap(), "1");
    }
    /// The daemon's first write starts the store process. Before the next one
    /// the daemon takes the store's lock for a moment, to see whether it is
    /// free, and a store process that comes just then ends. An idle project
    /// has no later write that starts another, so this does it with `stable`.
    /// Beside one that serves it ends by itself.
    pub(super) fn wait_for_store(&self, stable: impl Fn() -> Command) {
        let git = self.root.join(".git");
        let id = squeal_store::layout::worktree_id_for(&git).unwrap();
        let socket = self.home.join(format!("run/squeal-code-{id}.sock"));
        let end = Instant::now() + Duration::from_secs(20);
        let mut next = Instant::now() + Duration::from_secs(3);
        while !socket.exists() {
            let now = Instant::now();
            assert!(now < end, "store process did not bind {socket:?}");
            if now > next {
                next = now + Duration::from_secs(3);
                let stable = stable();
                // No child of the test, which would keep a zombie of it.
                ok(self
                    .cmd("sh")
                    .args(["-c", "\"$@\" </dev/null >/dev/null 2>&1 &", "sh"])
                    .arg(stable.get_program())
                    .args(stable.get_args())
                    .arg("store-process")
                    .arg(&git)
                    .args(["--store", "code"]));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn stored(&self, mut cmd: Command) {
        let out = cmd
            .args(["status", "--json", "a.test.mjs"])
            .output()
            .unwrap();
        let status = squeal_json::parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        let selection = &status["selection"];
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        assert_eq!(selection["reason"], "no-daemon");
        assert_eq!(selection["testFiles"][0]["verdict"], "pass");
        assert_eq!(selection["testFiles"][0]["state"], "current");
        assert_eq!(fs::read_to_string(self.home.join("runs")).unwrap(), "1");
    }
    fn wal(&self, ino: u64) {
        let dir = self.root.join(".git/squeal");
        let store = dir.join("store.sqlite");
        assert_eq!(store.metadata().unwrap().ino(), ino);
        for db in ["store", "code", "lint"] {
            let wal = dir.join(format!("{db}.sqlite-wal"));
            assert!(
                !wal.exists() || wal.metadata().unwrap().len() == 0,
                "{wal:?}"
            );
        }
        let conn = rusqlite::Connection::open_with_flags(
            store,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(conn.query_row("SELECT count(*) FROM results r JOIN checks c ON c.id=r.check_id WHERE c.test_path='a.test.mjs' AND c.kind='test' AND r.outcome='pass'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
    }
}
impl Drop for Repo<'_> {
    fn drop(&mut self) {
        let end = Instant::now() + Duration::from_secs(5);
        if let Ok(s) = Scratch::open_live_in(&self.root, Some(self.home.join("run")))
            && let Ok(owner) = socket::ping(&s, end)
        {
            let _ = socket::call(&s, &owner, &Request::Shutdown, end);
        }
        let _ = self.ts().arg("stop").output();
    }
}

fn interactive(repo: &Repo<'_>, reply: &str, code: i32) {
    let out = channel::terminal(repo.cmd("python3"), channel::opt_in(), reply);
    assert_eq!(out.status.code(), Some(code), "{out:?}");
}

fn declined(cmd: &mut Command) {
    let out = cmd.output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--yes"),
        "{out:?}"
    );
}

#[test]
fn one_execution_through_both_switches() {
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let r = Repo::new(home, "repo");
    let launcher = home.join("bin/squeal");
    let ts = format!(
        "#!/bin/sh\nexec node --disable-warning=ExperimentalWarning '{}' \"$@\"\n",
        root()
            .join("plugins/claude-code/dist/cli/squeal.mjs")
            .display()
    );
    fs::write(&launcher, &ts).unwrap();
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
    pack(home, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(r.ts().arg("start"));

    r.pass(&mut r.ts());
    r.wait_for_store(|| r.ts());
    // A linked worktree shares this exact store but has its own engine.
    let sibling = Repo {
        home,
        root: home.join("linked sibling"),
    };
    ok(r.cmd("git")
        .args(["worktree", "add", "--detach", "-q"])
        .arg(&sibling.root));
    fs::remove_file(sibling.root.join("a.test.mjs")).unwrap();
    fs::create_dir(sibling.root.join("node_modules")).unwrap();
    ok(sibling.ts().arg("start"));
    let ino = r
        .root
        .join(".git/squeal/store.sqlite")
        .metadata()
        .unwrap()
        .ino();
    let check = || ok(r.cmd(BIN).args(["update", "--check"]));
    let report = check();
    assert!(
        report.matches("TS daemon PID").count() == 2
            && report.contains(r.root.to_str().unwrap())
            && report.contains(sibling.root.to_str().unwrap())
            && report.contains("TS store process PID"),
        "{report}"
    );
    declined(r.cmd(BIN).arg("update").args(channel::opt_in()));
    interactive(&r, "n", 1);
    let mut pipe = r
        .cmd(BIN)
        .arg("update")
        .args(channel::opt_in())
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    pipe.stdin.take().unwrap().write_all(b"yes\n").unwrap();
    assert_eq!(pipe.wait().unwrap().code(), Some(1));
    assert_eq!(check(), report);
    assert_eq!(fs::read_to_string(&launcher).unwrap(), ts);
    assert!(!home.join("native").exists());
    ok(r.cmd(BIN).args(["update", "--yes"]).args(channel::opt_in()));
    assert!(!check().contains("PID"));
    r.wal(ino);
    let native = home.join("native/current/bin/squeal");
    r.stored(r.cmd(&native));
    ok(r.cmd(&launcher).arg("start"));
    r.pass(&mut r.cmd(&launcher));
    ok(sibling.cmd(&launcher).arg("start"));
    let native_report = check();
    assert!(
        native_report.contains("native clone daemon PID")
            && native_report.contains(r.root.to_str().unwrap())
            && native_report.contains(sibling.root.to_str().unwrap()),
        "{native_report}"
    );
    let repeat = ok(r
        .cmd(&launcher)
        .args(["update", "--yes"])
        .args(channel::opt_in()));
    assert_eq!(
        check(),
        native_report,
        "an intact reinstall stopped the daemon: {repeat}"
    );
    assert!(repeat.contains("up to date"), "{repeat}");
    declined(r.cmd(&launcher).args(["update", "--rollback"]));
    assert_eq!(check(), native_report);
    ok(r.cmd(&launcher).args(["update", "--rollback", "--yes"]));
    assert!(!check().contains("PID"));
    r.wal(ino);
    assert_eq!(fs::read_to_string(&launcher).unwrap(), ts);
    r.stored(r.cmd(&launcher));
    ok(r.cmd(&launcher).arg("start"));
    r.pass(&mut r.cmd(launcher));
    interactive(&r, "y", 0);
    r.wal(ino);
    r.stored(r.cmd(&native));
}

#[test]
fn a_command_mentioning_a_ts_daemon_is_not_a_writer() {
    let tmp = temp();
    let home = tmp.path();
    let report = ok(isolated(home, "python3")
        .args(["-c", "import subprocess, sys; subprocess.run([sys.argv[1], 'update', '--check'], check=True)"])
        .args([BIN, "squeal.mjs", "daemon"])
        .arg(home));
    assert!(!report.contains("PID"), "{report}");
}

#[test]
fn both_switches_stop_renamed_node_writers_after_plugin_removal() {
    if !has_packer() {
        return;
    }
    // Don't race the other switch's process inventory against exiting writers.
    stopped_after_plugin_removal(true);
    stopped_after_plugin_removal(false);
}

fn stopped_after_plugin_removal(installer: bool) {
    let tmp = temp();
    let home = tmp.path();
    let repo = Repo::new(home, "repo");
    let node = home.join("node-custom");
    let source = ok(repo.cmd("node").args(["-p", "process.execPath"]));
    fs::copy(source.trim(), &node).unwrap();
    let dist = home.join("dist");
    ok(repo
        .cmd("cp")
        .arg("-R")
        .arg(root().join("plugins/claude-code/dist"))
        .arg(&dist));
    let ts = || {
        let mut cmd = repo.cmd(&node);
        cmd.arg("--disable-warning=ExperimentalWarning")
            .arg(dist.join("cli/squeal.mjs"));
        cmd
    };
    fixture::release(home, if installer { "0.2.0-beta.266" } else { "0.2.0" });
    ok(ts().arg("start"));
    repo.pass(&mut ts());
    repo.wait_for_store(ts);
    fs::rename(&dist, home.join("dist.old")).unwrap();
    let check = || ok(repo.cmd(BIN).args(["update", "--check"]));
    let report = check();
    let pids = ["TS daemon PID ", "TS store process PID "].map(|prefix| {
        let (_, rest) = report
            .split_once(prefix)
            .unwrap_or_else(|| panic!("{report}"));
        rest.split_once(':').unwrap().0.parse::<u32>().unwrap()
    });
    assert_ne!(pids[0], pids[1]);
    if installer {
        let out = repo
            .cmd("sh")
            .arg(root().join("install.sh"))
            .args(["--native", "--yes", "--antigravity"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let notice = String::from_utf8(out.stderr).unwrap();
        for pid in pids {
            assert!(notice.contains(&format!("PID {pid}:")), "{notice}");
        }
    } else {
        ok(repo.cmd(BIN).args(["update", "--yes"]));
    }
    assert!(!check().contains("PID"));
    let table = squeal_ps::host_source()
        .unwrap()
        .process_table(None, None)
        .unwrap();
    for pid in pids {
        assert!(
            table
                .get(f64::from(pid))
                .is_none_or(|row| row.state.as_ref().is_some_and(|s| s == "Z")),
            "writer {pid} survived"
        );
    }
}

#[test]
fn unrelated_launcher_is_refused_before_drain() {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, "0.2.0");
    let launcher = home.join(".local/bin/squeal");
    fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    fs::write(&launcher, "#!/bin/sh\n# my own command\n").unwrap();
    unrecognized_before_drain(home);
}

#[test]
fn unrelated_symlink_is_refused_before_drain() {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, "0.2.0");
    let launcher = home.join(".local/bin/squeal");
    fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    let target = home.join("myapp/bin/squeal");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "#!/bin/sh\necho mine\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink(&target, &launcher).unwrap();
    unrecognized_before_drain(home);
    assert_eq!(launcher.read_link().unwrap(), target);
    assert_eq!(
        fs::read_to_string(target).unwrap(),
        "#!/bin/sh\necho mine\n"
    );
}

#[test]
fn launcher_impostors_are_refused_before_drain() {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, "0.2.0");
    // All eight refusals must leave the same pair of writers running.
    let repo = start_writers(home);
    for (_, script) in launchers::impostors() {
        for linked in [false, true] {
            let launcher = launchers::put_launcher(home, &script, linked);
            refused_before_drain(&repo, "unrecognized launcher");
            assert_eq!(launcher.is_symlink(), linked);
            if linked {
                assert_eq!(launcher.read_link().unwrap(), home.join("squeal.mjs"));
            }
            fs::remove_file(launcher).unwrap();
        }
    }
}

#[test]
fn launcher_names_alone_do_not_establish_ownership() {
    let tmp = temp();
    let home = tmp.path();
    let launcher = home.join("bin/squeal");
    let check = || ok(isolated(home, BIN).args(["update", "--check"]));
    for script in [
        "exec /myapp/bin/squeal",
        "node /myapp/squeal.mjs",
        "node other.mjs dist/cli/squeal.mjs",
        "node 'dist/cli/squeal.mjs'.other",
    ] {
        fs::write(&launcher, script).unwrap();
        assert!(check().contains("Current: unrecognized"), "{script}");
    }
    fs::remove_file(&launcher).unwrap();
    let target = home.join("squeal.mjs");
    std::os::unix::fs::symlink(&target, &launcher).unwrap();
    assert!(check().contains("Current: unrecognized"));
    fs::write(&target, "#!/bin/sh\necho mine\n").unwrap();
    assert!(check().contains("Current: unrecognized"));
    fs::write(&target, "# squeal-launcher format 8\n").unwrap();
    assert!(check().contains("Current: TypeScript"));
    fs::File::options()
        .write(true)
        .open(&target)
        .unwrap()
        .set_len((1 << 20) + 1)
        .unwrap();
    assert!(check().contains("Current: unrecognized"));
    fs::write(
        &target,
        "exec node './plugin dir/dist/cli/squeal.mjs' \"$@\"",
    )
    .unwrap();
    assert!(check().contains("Current: TypeScript"));
}

#[test]
fn mismatched_binary_is_refused_before_drain() {
    let tmp = temp();
    let home = tmp.path();
    fixture::write(home, fixture::script("0.1.812", "").as_bytes(), "0.2.0");
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    fs::write(
        home.join(".local/bin/squeal"),
        "#!/bin/sh\n# squeal-launcher format 10\n",
    )
    .unwrap();
    refused_before_drain(&start_writers(home), "staged binary version mismatch");
}

fn unrecognized_before_drain(home: &Path) {
    let report = ok(isolated(home, BIN)
        .env_remove("SQUEAL_BIN_DIR")
        .args(["update", "--check"]));
    assert!(report.contains("Current: unrecognized"), "{report}");
    assert!(!report.contains("Current: TypeScript"), "{report}");
    refused_before_drain(&start_writers(home), "unrecognized launcher");
}

pub(super) fn start_writers(home: &Path) -> Repo<'_> {
    let repo = Repo::new(home, "repo");
    if has_packer() {
        ok(repo.ts().arg("start"));
        repo.pass(&mut repo.ts());
        repo.wait_for_store(|| repo.ts());
    }
    repo
}

pub(super) fn refused_before_drain(repo: &Repo<'_>, reason: &str) {
    let home = repo.home;
    let launcher = home.join(".local/bin/squeal");
    let original = fs::read_to_string(&launcher).unwrap();
    let check = || {
        ok(repo.cmd(BIN).env_remove("SQUEAL_BIN_DIR").args([
            "update",
            "--check",
            "--version",
            "0.2.0",
        ]))
    };
    let before = check();
    assert!(
        !has_packer()
            || (before.contains("TS daemon PID") && before.contains("TS store process PID")),
        "{before}"
    );
    let output = repo
        .cmd(BIN)
        .env_remove("SQUEAL_BIN_DIR")
        .args(["update", "--yes"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(reason),
        "{output:?}"
    );
    assert_eq!(check(), before);
    assert_eq!(fs::read_to_string(launcher).unwrap(), original);
    assert!(!home.join("native/current").is_symlink());
    assert!(!home.join("native/previous.json").exists());
    assert!(!home.join("native/versions/0.2.0").exists());
}
