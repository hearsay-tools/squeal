use std::process::Command;

#[test]
fn no_store_is_not_a_pass() {
    let scratch = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .current_dir(scratch.path())
        .env_clear()
        .env("HOME", scratch.path())
        .args(["status", "test.js", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"available\": false"));
}

use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::{Value, parse};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

struct Repo {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}
impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let home = dir.path().canonicalize().unwrap();
        let root = home.join("repo");
        fs::create_dir(&root).unwrap();
        let repo = Repo {
            _dir: dir,
            root,
            home,
        };
        assert!(
            repo.cmd("git")
                .args(["init", "-q"])
                .status()
                .unwrap()
                .success()
        );
        crate::daemon::seed(&repo.root, &repo.home);
        repo
    }
    fn cmd(&self, bin: &str) -> Command {
        let mut cmd = Command::new(bin);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.home)
            .env("TMPDIR", &self.home)
            .env("XDG_RUNTIME_DIR", &self.home)
            .current_dir(&self.root);
        cmd
    }
    fn run(&self, args: &[&str], code: i32) -> String {
        let out = self
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn status(&self, args: &[&str], code: i32) -> Value {
        let out = self.run(&[&["status", "--json"][..], args].concat(), code);
        parse(&out).unwrap()
    }
    fn start(&self) -> std::process::Child {
        let child = self
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(["daemon", "."])
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while self.layout().is_none_or(|s| socket::ping(&s, end).is_err()) {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(20));
        }
        child
    }
    fn layout(&self) -> Option<Scratch> {
        Scratch::open_live_in(&self.root, Some(self.home.clone())).ok()
    }
    fn stop(&self) {
        let end = Instant::now() + Duration::from_secs(10);
        if let Some(s) = self.layout()
            && let Ok(owner) = socket::ping(&s, end)
        {
            let _ = socket::call(&s, &owner, &Request::Shutdown, end);
        }
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        self.stop();
    }
}

#[test]
fn named_wait_then_snapshot_and_stopped_store() {
    let r = Repo::new();
    let mut child = r.start();
    let pass = r.status(&["--wait", "10000", "x.test.mjs"], 0);
    assert_eq!(pass["selection"], pass["wait"]);
    assert_eq!(pass["selection"]["result"], "pass");
    let snapshot = r.status(&["."], 0);
    assert_eq!(snapshot["selection"], snapshot["named"]);
    assert_eq!(snapshot["selection"]["paths"][0]["kind"], "directory");
    assert_eq!(snapshot["selection"]["testFiles"][0]["verdict"], "pass");
    assert_eq!(snapshot["selection"]["complete"].as_bool(), Some(true));
    let mixed = r.status(&["missing", "x.test.mjs"], 3);
    assert_eq!(mixed["selection"]["reason"], "unmatched");
    r.stop();
    assert!(child.wait().unwrap().success());
    let old = r.status(&["--wait=20", "x.test.mjs"], 3);
    assert_eq!(old["selection"]["reason"], "no-daemon");
    assert_eq!(old["selection"]["testFiles"][0]["verdict"], "pass");
}
