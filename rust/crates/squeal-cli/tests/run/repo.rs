use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::Value;
use std::process::Command;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};

pub(super) struct Repo {
    _temp: tempfile::TempDir,
    home: PathBuf,
    pub(super) root: PathBuf,
}
impl Repo {
    pub(super) fn new() -> Self {
        let temp = tempfile::tempdir_in("/tmp").unwrap();
        let home = temp.path().canonicalize().unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let root = home.join("repo");
        fs::create_dir(&root).unwrap();
        let repo = Self {
            _temp: temp,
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
    pub(super) fn cmd(&self, name: &str) -> Command {
        let mut cmd = Command::new(name);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.home)
            .env("TMPDIR", &self.home)
            .env("XDG_RUNTIME_DIR", &self.home)
            .current_dir(&self.root);
        cmd
    }
    pub(super) fn put(&self, path: &str, data: &str) {
        fs::write(self.root.join(path), data).unwrap();
    }
    pub(super) fn cli(&self, args: &[&str], code: i32) -> String {
        let out = self
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {text} {err}");
        if code == 2 {
            return err;
        }
        assert!(err.is_empty(), "{err}");
        text
    }
    pub(super) fn json(&self, args: &[&str], code: i32) -> Value {
        let text = self.cli(args, code);
        squeal_json::parse(&text).unwrap()
    }
    pub(super) fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap()
    }
    pub(super) fn stop(&self) {
        let end = Instant::now() + Duration::from_secs(8);
        if let Ok(layout) = Scratch::open_live_in(&self.root, Some(self.home.clone()))
            && let Ok(owner) = socket::ping(&layout, end)
        {
            let _ = socket::call(&layout, &owner, &Request::Shutdown, end);
        }
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        self.stop();
    }
}
