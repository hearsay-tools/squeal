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

pub(super) struct Clone<'a> {
    home: &'a Path,
    pub(super) main: PathBuf,
}
impl<'a> Clone<'a> {
    fn new(home: &'a Path) -> Self {
        Self::at(home, "main tree")
    }
    pub(super) fn at(home: &'a Path, name: &str) -> Self {
        let main = home.join(name);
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
    pub(super) fn cmd(&self, cwd: &Path, bin: impl AsRef<std::ffi::OsStr>) -> Command {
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
    pub(super) fn linked(&self, name: &str) -> PathBuf {
        let path = self.home.join(name);
        ok(self
            .cmd(&self.main, "git")
            .args(["worktree", "add", "--detach", "-q"])
            .arg(&path));
        path
    }
    pub(super) fn update(&self, args: &[&str]) -> Output {
        self.cmd(self.home, BIN)
            .arg("update")
            .args(args)
            .output()
            .unwrap()
    }
    pub(super) fn check(&self) -> String {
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

pub(super) fn has_node() -> bool {
    present(
        "node",
        Command::new("node").arg("--version").output().is_ok(),
    )
}

// A native installation with a TS launcher to roll back to.
pub(super) fn installed(home: &Path) -> PathBuf {
    let launcher = home.join("bin/squeal");
    let ts = format!(
        "#!/bin/sh\n# squeal-launcher format 10\nexec node --disable-warning=ExperimentalWarning '{}' \"$@\"\n",
        root()
            .join("plugins/claude-code/dist/cli/squeal.mjs")
            .display()
    );
    fs::write(&launcher, &ts).unwrap();
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
    fixture::release(home, "0.2.0-beta.104");
    ok(isolated(home, "sh")
        .arg(root().join("install.sh"))
        .args(["--prerelease", "--yes"]));
    launcher
}

// Start native registrations in the main tree and two linked worktrees, and
// remove one of them.
fn removed_sibling(home: &Path) -> (Clone<'_>, PathBuf, PathBuf, PathBuf) {
    let launcher = installed(home);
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
        let names = fs::read_dir(&store)
            .unwrap()
            .map(|e| e.unwrap().file_name());
        // A daemon on a slow disk makes this one, for its log.
        let mut v: Vec<_> = names.filter(|name| name != "logs").collect();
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
    let status = clone
        .cmd(&clone.main, &launcher)
        .args(["status", "--json", "--wait", "30000", "a.test.mjs"])
        .output();
    let stop = clone.cmd(&clone.main, &launcher).arg("stop").output();
    let status = status.unwrap();
    assert!(status.status.success(), "{status:?}, stop: {stop:?}");
    let stop = stop.unwrap();
    assert!(stop.status.success(), "{stop:?}");
    let status = String::from_utf8(status.stdout).unwrap();
    assert_eq!(
        squeal_json::parse(&status).unwrap()["selection"]["result"],
        "pass",
        "{status}"
    );
}

// Only stdin belongs on the terminal. Losing the final PTY read on close
// must not discard the updater's diagnostic. Signal Rust at the prompt so
// it can register and inspect the new sibling before authorizing the switch.
const PROMPT: &str = "Stop all listed daemons and switch installations? [y/N] ";
const CONFIRM: &str = r#"
import os, pty, select, subprocess, sys, time
master, slave = pty.openpty()
with open('listing', 'wb') as listing:
    child = subprocess.Popen([sys.argv[1], 'update', '--rollback'],
                             stdin=slave, stdout=listing, stderr=subprocess.PIPE)
os.close(slave)
try:
    prompt = sys.argv[2].encode()
    seen = b''
    deadline = time.monotonic() + 60
    while seen != prompt:
        left = deadline - time.monotonic()
        if left <= 0 or not select.select([child.stderr], [], [], left)[0]:
            raise TimeoutError('no confirmation prompt')
        data = os.read(child.stderr.fileno(), len(prompt) - len(seen))
        if not data:
            raise RuntimeError(f'EOF before confirmation, status {child.poll()}')
        seen += data
        if not prompt.startswith(seen):
            raise RuntimeError(f"unexpected prompt: {seen!r}")
    os.write(1, b'?')
    if os.read(0, 1) != b'y':
        raise RuntimeError('confirmation cancelled')
    os.write(master, b'y\n')
    seen = b''
    while not seen.endswith(prompt):
        if not select.select([child.stderr], [], [], max(0, deadline - time.monotonic()))[0]:
            raise TimeoutError('no second prompt')
        data = os.read(child.stderr.fileno(), 4096)
        if not data:
            raise RuntimeError(f'EOF before second confirmation: {seen!r}')
        seen += data
    sys.stderr.buffer.write(seen)
    os.write(master, b'n\n')
    code = child.wait(timeout=90)
    _, tail = child.communicate(timeout=5)
    sys.stderr.buffer.write(tail)
    print(code)
finally:
    if child.poll() is None:
        child.kill()
        child.wait()
    os.close(master)
"#;

// Pin the server and each active engine, not the changing trace counters.
fn registrations(
    s: &Scratch,
    owner: &socket::Pong,
    report: &str,
    paths: &[&Path],
    gone: &Path,
) -> (i64, Vec<String>) {
    let end = Instant::now() + Duration::from_secs(5);
    let stats = socket::call(s, owner, &Request::Stats, end)
        .unwrap()
        .unwrap();
    let pid = stats["pid"].as_i64().unwrap();
    assert_eq!(Clone::listed(report).len(), paths.len() + 1, "{report}");
    for path in std::iter::once(s.common_dir()).chain(paths.iter().copied()) {
        let suffix = if path == gone { REMOVED } else { "" };
        let line = format!(
            "  native clone daemon PID {pid}: {}{suffix}",
            path.display()
        );
        assert!(report.lines().any(|l| l == line), "{line}: {report}");
    }
    let roots = stats["roots"].as_array().unwrap();
    assert_eq!(roots.len(), paths.len());
    let tokens = paths
        .iter()
        .map(|path| {
            let id = squeal_store::layout::worktree_id_of_real_path(path.to_str().unwrap());
            let row = roots.iter().find(|r| r["worktree"] == id.as_str()).unwrap();
            assert_eq!(row["phase"], "active");
            row["registration"].as_str().unwrap().to_owned()
        })
        .collect();
    (pid, tokens)
}

#[test]
fn a_changed_inventory_after_confirmation_asks_again() {
    use std::io::{Read, Write};
    use std::process::Stdio;
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let (clone, live, gone, launcher) = removed_sibling(home);
    let installed = fs::read(&launcher).unwrap();
    let current = home.join("native/current");
    let target = current.read_link().unwrap();
    let third = clone.linked("third");
    let s = Scratch::open_live_in(&clone.main, Some(home.join("run"))).unwrap();
    let owner = socket::ping(&s, Instant::now() + Duration::from_secs(5)).unwrap();
    assert_eq!(owner.lifecycle, socket::Lifecycle::Ready);
    let paths = [clone.main.as_path(), &live, &gone, &third];
    let listed = clone.check();
    let (pid, initial) = registrations(&s, &owner, &listed, &paths[..3], &gone);
    let mut wrapper = clone
        .cmd(home, "python3")
        .args(["-c", CONFIRM, BIN, PROMPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut prompt = [0];
    if wrapper
        .stdout
        .as_mut()
        .unwrap()
        .read_exact(&mut prompt)
        .is_err()
    {
        panic!("no prompt: {:?}", wrapper.wait_with_output().unwrap());
    }
    assert_eq!(prompt, *b"?");
    ok(clone.cmd(&third, BIN).arg("start"));
    let changed = clone.check();
    let (changed_pid, active) = registrations(&s, &owner, &changed, &paths, &gone);
    assert_eq!(changed_pid, pid);
    assert_eq!(active[..3], initial);
    wrapper.stdin.take().unwrap().write_all(b"y").unwrap();
    let out = wrapper.wait_with_output().unwrap();
    assert!(out.status.success(), "PTY wrapper failed: {out:?}");
    assert_eq!(out.stdout, b"1\n", "updater exit: {out:?}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(err.matches("retrying").count(), 1, "{err}");
    assert!(err.contains("squeal update: declined"), "{err}");
    assert_eq!(
        fs::read_to_string(home.join("listing")).unwrap(),
        listed + &changed
    );
    assert_eq!(fs::read(&launcher).unwrap(), installed);
    assert_eq!(current.read_link().unwrap(), target);
    assert_eq!(clone.check(), changed);
    assert_eq!(
        registrations(&s, &owner, &changed, &paths, &gone),
        (pid, active)
    );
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
        "cannot verify its path, so nothing was stopped; check again",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
    assert!(!err.contains("squeal stop"), "{err}");
    // Once the store is readable again, the check names it.
    let removed = format!("{}{REMOVED}", gone.display());
    assert!(Clone::listed(&clone.check()).contains(&removed.as_str()));
}
