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
        // At once: a daemon that looks meanwhile must not find it empty.
        let new = self.root.join("../put");
        fs::write(&new, data).unwrap();
        fs::rename(new, self.root.join(path)).unwrap();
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
    /// With any verdict. The daemon looks at the worktree and its HEAD.
    pub(super) fn wait_for_status(&self) {
        let mut cmd = self.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd.args(["status", "--wait", "1000"]).output().unwrap();
        assert!(matches!(out.status.code(), Some(0 | 3)), "{out:?}");
    }
    pub(super) fn json(&self, args: &[&str], code: i32) -> Value {
        let text = self.cli(args, code);
        squeal_json::parse(&text).unwrap()
    }
    pub(super) fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap()
    }
    /// The folder has Vitest in place of the tests of the fixture.
    pub(super) fn only_vitest(&self, test: &str, more: &str) {
        for file in fs::read_dir(&self.root).unwrap().map(|f| f.unwrap().path()) {
            if file.to_str().unwrap().ends_with(".test.mjs") {
                fs::remove_file(file).unwrap();
            }
        }
        self.put("squeal.config.json", "{}");
        self.put("package.json", r#"{"type":"module"}"#);
        self.put(".gitignore", "node_modules/\n");
        let config = format!("export default {{{more}test:{{{test},include:['*.test.mjs']}}}};");
        self.put("vitest.config.mjs", &config);
        let modules = self.root.join("node_modules");
        fs::create_dir_all(&modules).unwrap();
        for name in ["vitest", "@vitest"] {
            let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/");
            let real = fs::canonicalize(format!("{real}{name}")).unwrap();
            std::os::unix::fs::symlink(real, modules.join(name)).unwrap();
        }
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

#[test]
fn on_demand_remote_wakes_and_never_credits_an_unreachable_runner() {
    use squeal_json::{array, object, to_string};
    let repo = Repo::new();
    let config = repo.home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let remote = object! {
        "target"=>"fake", "start"=>"on-demand", "runners"=>array!["node-test"],
        "lanes"=>"all", "planning"=>"local", "whenLost"=>"not-run",
        "diskCheck"=>object!{"enabled"=>false}
    };
    let settings = object! {"repositories"=>object!{repo.root.to_str().unwrap()=>remote}};
    fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
    let ssh = repo.home.join("ssh");
    fs::write(&ssh, "#!/bin/sh\n: > \"$HOME/entered\"\nexit 255\n").unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o700)).unwrap();
    let path = squeal_worktree::path_first(&ssh, std::env::var_os("PATH").as_deref()).unwrap();
    let output = repo
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("PATH", path)
        .args(["run", "tests", "--wait", "5000"])
        .output()
        .unwrap();
    assert!(repo.home.join("entered").exists(), "{output:?}");
    assert_eq!(output.status.code(), Some(3), "{output:?}");
}

#[test]
fn a_page_cannot_continue_across_revisions() {
    use squeal_daemon::{
        launch,
        socket::{Explicit, Refusal},
    };
    let r = Repo::new();
    r.put("squeal.config.json", super::CONFIG);
    r.put("z.test.mjs", super::FAIL);
    r.cli(&["run", "tests", "--wait", "10000"], 0);
    let layout = Scratch::open_live_in(&r.root, Some(r.home.clone())).unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    let owner = socket::ping(&layout, end).unwrap();
    let stats = socket::call(&layout, &owner, &Request::Stats, end)
        .unwrap()
        .unwrap();
    let id = squeal_store::layout::worktree_id_for(&r.root).unwrap();
    let registration = launch::registration(&stats, &owner.incarnation, &id)
        .unwrap()
        .unwrap();
    let page = |offset| {
        socket::call(
            &layout,
            &owner,
            &Request::Explicit {
                root: r.root.clone(),
                registration: registration.clone(),
                action: Explicit::Page {
                    revision: 0,
                    offset,
                    rest: None,
                },
            },
            end,
        )
        .unwrap()
    };
    assert!(page(0).is_ok());
    r.put("x.test.mjs", super::FAIL);
    r.cli(&["run", "tests", "--wait", "10000"], 1);
    assert_eq!(page(1).unwrap_err(), Refusal::Invalid);
}
