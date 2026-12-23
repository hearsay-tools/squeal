//! The 032-426 fixture: an isolated HOME/XDG, real native registrations
//! through the shipping hook, the test registry and a logging fake provider.
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::{Value, object, parse, to_string};
use squeal_remote::presence::machine_scope;
use squeal_store::layout::worktree_id_for;
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

/// The CLI's clock (`SQUEAL_TEST_NOW_MS`) and two lease ages against it.
pub(super) const NOW: i64 = 7_200_000;
pub(super) const FRESH: i64 = NOW - 12_000;
pub(super) const STALE: i64 = NOW - squeal_remote::lease::LEASE_TTL_MS - 1;

pub(super) const POOLS: &str = r#"{"pools":{"local":{"provider":"local","maxLeases":4},
  "cloud":{"provider":"command","keep":0,"keepHours":2,"providerConfig":{
    "acquire":["unused"],"sleep":["/bin/sh","-c","echo sleep:$SQUEAL_MACHINE_ID >> $HOME/log"],
    "release":["/bin/sh","-c","echo release:$SQUEAL_MACHINE_ID >> $HOME/log"]}}},
  "repositories":{"/repo":{"stack":["local","cloud"]}}}"#;

pub(super) struct Host {
    _dir: tempfile::TempDir,
    pub(super) home: PathBuf,
    pub(super) root: PathBuf,
    pub(super) roots: Vec<PathBuf>,
}

impl Host {
    pub(super) fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let home = dir.path().canonicalize().unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(home.join("squeal")).unwrap();
        fs::set_permissions(home.join("squeal"), fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(home.join("squeal/pools.json"), POOLS).unwrap();
        let root = home.join("repo");
        fs::create_dir(&root).unwrap();
        Self {
            _dir: dir,
            home,
            root,
            roots: vec![],
        }
    }
    pub(super) fn env(&self, program: &str, cwd: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.home)
            .env("TMPDIR", &self.home)
            .env("XDG_RUNTIME_DIR", &self.home)
            // The daemons never see the test registry or its pools.
            .env("XDG_CONFIG_HOME", self.home.join("daemon-config"))
            .env("XDG_STATE_HOME", self.home.join("daemon-state"))
            .current_dir(cwd);
        cmd
    }
    pub(super) fn git(&self, cwd: &Path, args: &[&str]) {
        let out = self.env("git", cwd).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }
    /// A clone with a committed config and test, as `daemon::seed` writes it.
    pub(super) fn clone(&self) {
        self.git(&self.root, &["init", "-q"]);
        crate::daemon::seed(&self.root, &self.home);
    }
    pub(super) fn sibling(&self, name: &str) -> PathBuf {
        let path = self.home.join(name);
        self.git(
            &self.root,
            &["worktree", "add", "-q", path.to_str().unwrap()],
        );
        fs::create_dir(path.join("node_modules")).unwrap();
        path
    }
    /// A healthy SessionStart through the shipping CLI registers `root`.
    pub(super) fn register(&mut self, root: &Path) {
        let payload = to_string(&object! {
            "cwd"=>".",
            "session_id"=>format!("s426-{}", self.roots.len()),
            "hook_event_name"=>"SessionStart",
            "source"=>"startup"
        });
        let mut child = self
            .env(env!("CARGO_BIN_EXE_squeal"), root)
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .args(["hook", "claude-code", "session-start"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(payload.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("registered at revision"), "{out:?}");
        self.roots.push(root.to_owned());
        assert!(self.registered(root));
    }
    pub(super) fn registered(&self, root: &Path) -> bool {
        let by = Instant::now() + Duration::from_secs(2);
        let Ok(layout) = Scratch::open_live_in(root, Some(self.home.clone())) else {
            return false;
        };
        let Ok(owner) = socket::ping(&layout, by) else {
            return false;
        };
        let stats = socket::call(&layout, &owner, &Request::Stats, by)
            .unwrap()
            .unwrap();
        let id = worktree_id_for(root).unwrap();
        stats["roots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["worktree"].as_str() == Some(&id))
    }
    pub(super) fn stop(&self, root: &Path) {
        let out = self
            .env(env!("CARGO_BIN_EXE_squeal"), root)
            .arg("stop")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(!self.registered(root));
    }
    pub(super) fn registry(&self) -> PathBuf {
        self.home.join("squeal/remote-machines.json")
    }
    pub(super) fn write(&self, rows: Vec<Value>) {
        let value = object!("v"=>1, "machines"=>rows);
        fs::write(self.registry(), to_string(&value)).unwrap();
    }
    pub(super) fn rows(&self) -> Vec<Value> {
        let text = fs::read_to_string(self.registry()).unwrap();
        parse(&text).unwrap()["machines"]
            .as_array()
            .unwrap()
            .to_vec()
    }
    pub(super) fn pools(&self, args: &[&str], runtime: &Path) -> Output {
        self.env(env!("CARGO_BIN_EXE_squeal"), &self.home)
            .env("SQUEAL_TEST_NOW_MS", NOW.to_string())
            .env("XDG_CONFIG_HOME", &self.home)
            .env("XDG_RUNTIME_DIR", runtime)
            .env("XDG_STATE_HOME", &self.home)
            .arg("pools")
            .args(args)
            .output()
            .unwrap()
    }
    /// `pools list --json`: `leaseHeld` of each slot and machine, by id.
    pub(super) fn held(&self, runtime: &Path) -> Vec<(String, bool)> {
        let out = self.pools(&["list", "--json"], runtime);
        assert!(out.status.success(), "{out:?}");
        let v = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        let mut held = vec![];
        for kind in ["slots", "machines"] {
            for row in v[kind].as_array().unwrap() {
                // A private machine has no lease to hold.
                if let Some(lease) = row["leaseHeld"].as_bool() {
                    held.push((row["id"].as_str().unwrap().to_owned(), lease));
                }
            }
        }
        held
    }
    pub(super) fn prune(&self) -> String {
        let out = self.pools(&["prune"], &self.home);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    pub(super) fn released(&self) -> String {
        fs::read_to_string(self.home.join("log")).unwrap_or_default()
    }
}

impl Host {
    /// Wait until no process holds the clone's lifetime lock.
    pub(super) fn idle(&self) {
        let lock = self.root.join(".git/squeal/daemon-lifetime.lock");
        let by = Instant::now() + Duration::from_secs(10);
        while let Ok(file) = fs::File::open(&lock)
            && file.try_lock().is_err()
        {
            assert!(Instant::now() < by, "clone daemon still running");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A directory's entries, except the store's SQLite sidecars: the legacy
/// probe's read-only open of a WAL store may create them.
pub(super) fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !matches!(n.as_str(), "store.sqlite-shm" | "store.sqlite-wal"))
        .collect();
    names.sort();
    names
}

impl Drop for Host {
    fn drop(&mut self) {
        for root in self.roots.iter().rev() {
            let _ = self
                .env(env!("CARGO_BIN_EXE_squeal"), root)
                .arg("stop")
                .output();
        }
        if let Ok(layout) = Scratch::open_live_in(&self.root, Some(self.home.clone()))
            && let Ok(owner) = socket::ping(&layout, Instant::now() + Duration::from_secs(2))
        {
            let _ = socket::call(
                &layout,
                &owner,
                &Request::Shutdown,
                Instant::now() + Duration::from_secs(8),
            );
        }
        let lock = self.root.join(".git/squeal/daemon-lifetime.lock");
        let by = Instant::now() + Duration::from_secs(10);
        while let Ok(file) = fs::File::open(&lock)
            && file.try_lock().is_err()
            && Instant::now() < by
        {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

pub(super) fn lease(root: &Path, at: i64) -> Value {
    let id = worktree_id_for(root).unwrap_or_else(|_| "0".repeat(16));
    object!("worktreeId"=>id,"worktreeRoot"=>root.to_str().unwrap(),"scope"=>machine_scope(),"leaseSeenAt"=>at)
}
pub(super) fn slot(root: &Path, index: i64, at: i64) -> Value {
    let lease = lease(root, at);
    object!("scope"=>machine_scope(),"provider"=>"slot","id"=>format!("slot:local:{index}"),
    "worktreeId"=>lease["worktreeId"].clone(),"worktreeRoot"=>root.to_str().unwrap(),"repositoryKey"=>"/repo",
    "pool"=>"local","slotIndex"=>index,"destination"=>"","sshArgs"=>Vec::<Value>::new(),"places"=>object!(),
    "capabilities"=>object!(),"status"=>"awake","createdAt"=>0,"lastUsedAt"=>at,"lease"=>lease)
}
/// A shareable guest of the keep-0 pool: unleased, a prune evicts it.
pub(super) fn guest(root: &Path, id: &str, at: i64) -> Value {
    let lease = lease(root, at);
    object!("scope"=>machine_scope(),"provider"=>"command","id"=>id,
    "worktreeId"=>lease["worktreeId"].clone(),"worktreeRoot"=>root.to_str().unwrap(),"repositoryKey"=>"/repo",
    "pool"=>"cloud","template"=>"vm","destination"=>"host","sshArgs"=>Vec::<Value>::new(),"places"=>object!(),
    "capabilities"=>object!("sleepOnIdle"=>true),"status"=>"awake","createdAt"=>0,"lastUsedAt"=>at,"lease"=>lease)
}
/// A private machine no daemon used for its pool's two keep hours.
pub(super) fn private(root: &Path, id: &str) -> Value {
    let Value::Object(mut v) = guest(root, id, 0) else {
        unreachable!("a guest is an object")
    };
    v.insert("capabilities", object!("sleepOnIdle"=>false));
    v.insert("status", "detached");
    v.insert("lease", Value::Null);
    Value::Object(v)
}
/// A clone only a stable daemon used: its store records the worktree, with
/// no daemon now and no legacy lock left.
pub(super) fn stable_clone(host: &Host, root: &Path) {
    fs::create_dir(root).unwrap();
    host.git(root, &["init", "-q"]);
    let dir = root.join(".git/squeal");
    fs::create_dir(&dir).unwrap();
    let db = rusqlite::Connection::open(dir.join("store.sqlite")).unwrap();
    db.execute_batch(
        "PRAGMA user_version=1; CREATE TABLE meta(key,value);
         CREATE TABLE worktrees(id,root,common_dir,is_main,registered_at,daemon_socket,
           daemon_started_at,daemon_heartbeat_at,daemon_heartbeat_interval_ms,daemon_version);",
    )
    .unwrap();
    let id = worktree_id_for(root).unwrap();
    db.execute(
        "INSERT INTO worktrees VALUES (?1, ?2, ?3, 1, 0, NULL, NULL, 1000, NULL, NULL)",
        [
            &id,
            root.to_str().unwrap(),
            dir.parent().unwrap().to_str().unwrap(),
        ],
    )
    .unwrap();
}
/// Each record's id and lease: its owner and heartbeat.
pub(super) fn leases<'a>(rows: impl IntoIterator<Item = &'a Value>) -> Vec<(Value, Value)> {
    rows.into_iter()
        .map(|r| (r["id"].clone(), r["lease"].clone()))
        .collect()
}
pub(super) fn pair(id: &str, held: bool) -> (String, bool) {
    (id.to_owned(), held)
}
