use super::binary;
use rusqlite::{Connection, OptionalExtension};
use squeal_daemon::{
    launch,
    scratch::Scratch,
    socket::{self, Pong, Request},
};
use squeal_json::{Value, object, parse, to_string};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

pub fn wait(mut done: impl FnMut() -> bool) {
    let by = Instant::now() + Duration::from_secs(12);
    while !done() {
        assert!(Instant::now() < by, "timed out waiting for fixture");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub struct Repo {
    _dir: tempfile::TempDir,
    pub home: PathBuf,
    pub root: PathBuf,
    daemon: Option<Child>,
}
impl Drop for Repo {
    fn drop(&mut self) {
        self.stop();
    }
}
impl Repo {
    pub fn stop(&mut self) {
        if let Some(mut daemon) = self.daemon.take() {
            if let Some((layout, owner)) = self.live() {
                let _ = socket::call(
                    &layout,
                    &owner,
                    &Request::Shutdown,
                    Instant::now() + Duration::from_secs(10),
                );
            }
            let by = Instant::now() + Duration::from_secs(3);
            while Instant::now() < by {
                if daemon.try_wait().ok().flatten().is_some() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = daemon.kill();
            let _ = daemon.wait();
        }
    }
    pub fn seeded() -> Self {
        let mut repo = Self::new();
        repo.start();
        repo.stop();
        repo
    }
    pub fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let home = dir.path().canonicalize().unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let root = home.join("repo");
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(home.join(".config/squeal")).unwrap();
        fs::write(
            home.join(".config/squeal/config.json"),
            r#"{"capacity":{"hostSlots":1}}"#,
        )
        .unwrap();
        fs::write(root.join("squeal.config.json"),r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#).unwrap();
        fs::write(
            root.join("x.test.mjs"),
            "import test from 'node:test';test('works',()=>{})",
        )
        .unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        for args in [
            &["init", "-q"][..],
            &["add", "."],
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.org",
                "commit",
                "-qm",
                "init",
            ],
        ] {
            assert!(
                Command::new("git")
                    .env_clear()
                    .env("HOME", &home)
                    .env("PATH", std::env::var_os("PATH").unwrap())
                    .current_dir(&root)
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        Self {
            _dir: dir,
            home,
            root,
            daemon: None,
        }
    }
    pub fn cli(&self) -> Command {
        let mut cmd = binary(&self.home);
        let path = std::env::var_os("PATH").unwrap();
        cmd.current_dir(&self.root).env(
            "PATH",
            std::env::join_paths(
                std::iter::once(self.home.clone()).chain(std::env::split_paths(&path)),
            )
            .unwrap(),
        );
        cmd
    }
    pub fn remote(&self, lost: &str) {
        let lane = object! {"target"=>"fake","start"=>"on-demand","runners"=>squeal_json::array!["node-test"],"lanes"=>"all","planning"=>"local","whenLost"=>lost,"diskCheck"=>object!{"enabled"=>false}};
        let pools = object! {"repositories"=>object!{self.root.to_str().unwrap()=>lane}};
        fs::write(
            self.home.join(".config/squeal/pools.json"),
            to_string(&pools),
        )
        .unwrap();
        let ssh = self.home.join("ssh");
        fs::write(
            &ssh,
            r##"#!/bin/sh
set -eu
for cmd; do :; done
printf '%s\n' "$cmd" >> "$HOME/ssh.log"
case "$cmd" in
  *'kill -s TERM'*) touch "$HOME/forwarded"; exec sleep 15;;
  'exec sh -c '*)
    if [ -f "$HOME/fail" ]; then exit 255; fi
    if [ -f "$HOME/stall" ]; then touch "$HOME/started"; exec sleep 10; fi;;
esac
HOME="$HOME/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
"##,
        )
        .unwrap();
        fs::set_permissions(ssh, fs::Permissions::from_mode(0o700)).unwrap();
    }
    pub fn db(&self) -> Connection {
        Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap()
    }
    pub fn entries(&self) -> Vec<Value> {
        let row: Option<String> = self
            .db()
            .query_row(
                "SELECT value FROM meta WHERE key LIKE 'command-hold:%'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        row.map(|s| parse(&s).unwrap()["entries"].as_array().unwrap().clone())
            .unwrap_or_default()
    }
    pub fn marks(&self) -> Vec<Value> {
        let mut marks = vec![];
        for entry in fs::read_dir(self.home.join("squeal"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("pool.mark.exec.")
                && let Ok(s) = fs::read_to_string(entry.path())
            {
                marks.push(parse(&s).unwrap());
            }
        }
        marks
    }
    pub fn live(&self) -> Option<(Scratch, Pong)> {
        let layout = Scratch::open_live_in(&self.root, Some(self.home.clone())).ok()?;
        let owner = socket::ping(&layout, Instant::now() + Duration::from_secs(2)).ok()?;
        Some((layout, owner))
    }
    pub fn observation(&self) -> Option<Value> {
        let (layout, owner) = self.live()?;
        let by = Instant::now() + Duration::from_secs(2);
        let stats = socket::call(&layout, &owner, &Request::Stats, by)
            .ok()?
            .ok()?;
        let id = squeal_store::layout::worktree_id_for(&self.root).unwrap();
        let registration = launch::registration(&stats, &owner.incarnation, &id).ok()??;
        let request = Request::Status {
            root: self.root.clone(),
            registration,
            files: false,
        };
        let result = socket::call(&layout, &owner, &request, by).ok()?.ok()?;
        Some(result["observation"].clone())
    }
    pub fn start(&mut self) {
        self.daemon = Some(
            self.cli()
                .args(["daemon", "."])
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        );
        wait(|| {
            self.observation()
                .is_some_and(|o| o["held"].as_bool().is_some())
        });
    }
}
