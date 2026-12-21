//! 032-427: a native clone daemon still registers a linked worktree that
//! `git worktree remove` deleted, beside a live sibling. The updater names
//! it from its hash-proven store row, retires it only through the clone's
//! fenced Shutdown, and this checkout's TypeScript build (its plugin bundle,
//! at the root package.json version, stamped or not) then serves the
//! flushed store. Disposable HOME only.
//!
//! Needs the shipping plugin bundle and Node. From `rust/`:
//! `cargo test --locked -p squeal-cli --test cli -- update::removed --nocapture`
use super::*;
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use std::{
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Output,
    time::{Duration, Instant},
};

const CONFIG: &str =
    r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#;
const TEST: &str = "import test from 'node:test'; test('removed',()=>{});";
const REMOVED: &str = " (removed from Git)";

struct Clone<'a> {
    home: &'a Path,
    main: PathBuf,
}
impl<'a> Clone<'a> {
    fn new(home: &'a Path) -> Self {
        let main = home.join("main tree");
        fs::create_dir(&main).unwrap();
        let clone = Self { home, main };
        fs::write(clone.main.join("squeal.config.json"), CONFIG).unwrap();
        fs::write(clone.main.join("a.test.mjs"), TEST).unwrap();
        clone.git(&["init", "-q"]);
        clone.git(&["add", "."]);
        clone.git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-qm",
            "fixture",
        ]);
        clone
    }
    fn cmd(&self, cwd: &Path, bin: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut cmd = isolated(self.home, bin);
        cmd.current_dir(cwd).env(
            "SQUEAL_RUNNER_HOST",
            root().join("plugins/claude-code/dist/cli/squeal.mjs"),
        );
        cmd
    }
    fn git(&self, args: &[&str]) -> String {
        ok(self.cmd(&self.main, "git").args(args))
    }
    fn linked(&self, name: &str) -> PathBuf {
        let path = self.home.join(name);
        ok(self
            .cmd(&self.main, "git")
            .args(["worktree", "add", "--detach", "-q"])
            .arg(&path));
        path
    }
    fn update(&self, args: &[&str]) -> Output {
        self.cmd(self.home, BIN)
            .arg("update")
            .args(args)
            .output()
            .unwrap()
    }
    fn check(&self) -> String {
        let out = self.update(&["--rollback", "--check"]);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success(), "{text}{out:?}");
        text
    }
    // The listed lines of one daemon, without the shared header.
    fn listed(report: &str) -> Vec<&str> {
        report
            .lines()
            .filter(|l| l.contains("native clone daemon PID"))
            .map(|l| l.split_once(": ").unwrap().1)
            .collect()
    }
}
impl Drop for Clone<'_> {
    fn drop(&mut self) {
        let end = Instant::now() + Duration::from_secs(5);
        if let Ok(s) = Scratch::open_live_in(&self.main, Some(self.home.join("run")))
            && let Ok(owner) = socket::ping(&s, end)
        {
            let _ = socket::call(&s, &owner, &Request::Shutdown, end);
        }
    }
}

// Every file under `dir`, with its bytes: a new clone must stay as it was.
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = vec![];
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

fn has_node() -> bool {
    Command::new("node").arg("--version").output().is_ok()
}

// Install a TS launcher to roll back to, then start native registrations
// in the main tree and two linked worktrees, and remove one of them.
fn removed_sibling(home: &Path) -> (Clone<'_>, PathBuf, PathBuf, PathBuf) {
    let launcher = home.join("bin/squeal");
    let ts = format!(
        "#!/bin/sh\n# squeal-launcher format 10\nexec node --disable-warning=ExperimentalWarning '{}' \"$@\"\n",
        root()
            .join("plugins/claude-code/dist/cli/squeal.mjs")
            .display()
    );
    fs::write(&launcher, &ts).unwrap();
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
    fixture::release(home, "0.2.0-beta.5");
    ok(isolated(home, "sh")
        .arg(root().join("install.sh"))
        .args(["--prerelease", "--yes"]));
    let clone = Clone::new(home);
    let live = clone.linked("live sibling");
    let gone = clone.linked("removed sibling");
    for dir in [&clone.main, &live, &gone] {
        ok(clone.cmd(dir, BIN).arg("start"));
    }
    let before = Clone::listed(&clone.check()).len();
    assert_eq!(before, 4, "the common dir and three worktrees");
    clone.git(&["worktree", "remove", "--force", gone.to_str().unwrap()]);
    assert!(!gone.exists());
    (clone, live, gone, launcher)
}

#[test]
fn a_removed_linked_worktree_is_named_and_retired_with_its_clone() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let (clone, live, gone, launcher) = removed_sibling(home);
    let store = clone.main.join(".git/squeal");
    let files = || {
        let mut v: Vec<_> = fs::read_dir(&store)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        v.sort();
        v
    };
    let names = files();
    let report = clone.check();
    assert_eq!(files(), names, "--check creates no store file");
    let listed = Clone::listed(&report);
    let removed = format!("{}{REMOVED}", gone.display());
    assert!(listed.contains(&removed.as_str()), "{report}");
    for path in [&clone.main, &live] {
        assert!(listed.contains(&path.to_str().unwrap()), "{report}");
    }
    assert_eq!(listed.iter().filter(|l| l.ends_with(REMOVED)).count(), 1);

    // A new clone at the former path is only a label for the old row: the
    // check reads none of it and the retirement leaves it as it was.
    let reuse = Command::new("git")
        .args(["init", "-q"])
        .arg(&gone)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .status()
        .unwrap();
    assert!(reuse.success());
    fs::write(gone.join("keep.txt"), "new clone").unwrap();
    let untouched = tree(&gone);
    assert_eq!(clone.check(), report);

    ok(clone.cmd(home, BIN).args(["update", "--rollback", "--yes"]));
    assert_eq!(tree(&gone), untouched);
    assert!(!clone.check().contains("PID"));
    for name in ["store", "code", "lint"] {
        let wal = store.join(format!("{name}.sqlite-wal"));
        assert!(
            !wal.exists() || wal.metadata().unwrap().len() == 0,
            "{wal:?}"
        );
    }

    // The restored TypeScript build is this checkout's, exactly, and it
    // opens the flushed store.
    let package = fs::read_to_string(root().join("package.json")).unwrap();
    let expected = squeal_json::parse(&package).unwrap()["version"]
        .as_str()
        .unwrap()
        .to_owned();
    let version = ok(clone.cmd(&clone.main, &launcher).arg("--version"));
    assert_eq!(version.trim_end(), expected);
    ok(clone.cmd(&clone.main, &launcher).arg("start"));
    let status = ok(clone.cmd(&clone.main, &launcher).args([
        "status",
        "--json",
        "--wait",
        "30000",
        "a.test.mjs",
    ]));
    let _ = clone.cmd(&clone.main, &launcher).arg("stop").output();
    assert_eq!(
        squeal_json::parse(&status).unwrap()["selection"]["result"],
        "pass",
        "{status}"
    );
}

// A registration that changes after the listing refuses the confirmed
// cutover, and nothing switches.
#[test]
fn a_changed_inventory_after_confirmation_refuses() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let (clone, _live, _gone, launcher) = removed_sibling(home);
    let installed = fs::read(&launcher).unwrap();
    let third = clone.linked("third");
    let out = clone
        .cmd(home, "python3")
        .args([
            "-c",
            r#"
import errno, os, pty, select, subprocess, sys, time
squeal, third = sys.argv[1], sys.argv[2]
master, slave = pty.openpty()
child = subprocess.Popen([squeal, 'update', '--rollback'], stdin=slave, stderr=slave)
os.close(slave)
# None: nothing before the deadline. b'': the output ended, which Linux
# reports as EIO and macOS as an empty read.
def chunk(deadline):
    ready, _, _ = select.select([master], [], [], max(0.0, deadline - time.monotonic()))
    if not ready:
        return None
    try:
        return os.read(master, 4096)
    except OSError as e:
        if e.errno != errno.EIO:
            raise
        return b''
seen = b''
deadline = time.monotonic() + 60
while b'[y/N]' not in seen:
    data = chunk(deadline)
    if not data:
        child.kill()
        why = 'the deadline passed' if data is None else 'the output ended'
        sys.stderr.write('no confirmation prompt: ' + why + '\n' + seen.decode(errors='replace'))
        sys.exit(3)
    seen += data
subprocess.run([squeal, 'start'], cwd=third, check=True)
os.write(master, b'y\n')
code = child.wait(timeout=90)
deadline = time.monotonic() + 5
while True:
    data = chunk(deadline)
    if not data:
        break
    seen += data
sys.stdout.write(seen.decode(errors='replace'))
sys.exit(code)
"#,
            BIN,
            third.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}{out:?}");
    assert!(
        text.contains("daemon inventory changed; check again"),
        "{text}"
    );
    assert_eq!(fs::read(&launcher).unwrap(), installed);
    assert!(home.join("native/current").is_symlink());
    assert!(clone.check().contains(REMOVED));
}

// Without a safe read of the row that proves it, the updater refuses with
// the daemon, clone and worktree, names no path to stop, and never skips
// that writer.
#[test]
fn an_unnamed_removed_worktree_refuses_without_naming_a_path() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let clone = Clone::new(home);
    let gone = clone.linked("gone");
    ok(clone.cmd(&clone.main, BIN).arg("start"));
    ok(clone.cmd(&gone, BIN).arg("start"));
    clone.git(&["worktree", "remove", "--force", gone.to_str().unwrap()]);
    // Hide the row from the updater only: the daemon keeps its open file.
    let store = clone.main.join(".git/squeal/store.sqlite");
    let mode = store.metadata().unwrap().permissions();
    fs::set_permissions(&store, fs::Permissions::from_mode(0o000)).unwrap();
    let out = clone.update(&["--rollback", "--check"]);
    fs::set_permissions(&store, mode).unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let id = squeal_store::layout::worktree_id_of_real_path(gone.to_str().unwrap());
    for part in [
        "native clone daemon PID ",
        clone.main.to_str().unwrap(),
        id.as_str(),
        "which Git no longer lists",
        "no safe read names its path, so nothing was stopped; check again",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
    assert!(!err.contains("squeal stop"), "{err}");
    // Once the store is readable again, the check names it.
    let removed = format!("{}{REMOVED}", gone.display());
    assert!(Clone::listed(&clone.check()).contains(&removed.as_str()));
}
