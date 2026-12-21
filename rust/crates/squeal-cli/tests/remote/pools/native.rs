//! 032-426: a same-scope lease of a worktree that a native clone daemon
//! serves is held while that daemon has the root registered, though native
//! writes no legacy heartbeat row or per-worktree lock. Real registrations
//! through the shipping hook, an isolated HOME/XDG and registry, and a fake
//! command provider that only logs a release.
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
const NOW: i64 = 7_200_000;
const FRESH: i64 = NOW - 12_000;
const STALE: i64 = NOW - squeal_remote::lease::LEASE_TTL_MS - 1;

const POOLS: &str = r#"{"pools":{"local":{"provider":"local","maxLeases":4},
  "cloud":{"provider":"command","keep":0,"keepHours":2,"providerConfig":{
    "acquire":["unused"],"sleep":["/bin/sh","-c","echo sleep:$SQUEAL_MACHINE_ID >> $HOME/log"],
    "release":["/bin/sh","-c","echo release:$SQUEAL_MACHINE_ID >> $HOME/log"]}}},
  "repositories":{"/repo":{"stack":["local","cloud"]}}}"#;

struct Host {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
    roots: Vec<PathBuf>,
}

impl Host {
    fn new() -> Self {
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
    fn env(&self, program: &str, cwd: &Path) -> Command {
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
    fn git(&self, cwd: &Path, args: &[&str]) {
        let out = self.env("git", cwd).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }
    /// A clone with a committed config and test, as `daemon::seed` writes it.
    fn clone(&self) {
        self.git(&self.root, &["init", "-q"]);
        crate::daemon::seed(&self.root, &self.home);
    }
    fn sibling(&self, name: &str) -> PathBuf {
        let path = self.home.join(name);
        self.git(
            &self.root,
            &["worktree", "add", "-q", path.to_str().unwrap()],
        );
        fs::create_dir(path.join("node_modules")).unwrap();
        path
    }
    /// A healthy SessionStart through the shipping CLI registers `root`.
    fn register(&mut self, root: &Path) {
        let payload = to_string(&object! {
            "cwd"=>".", "session_id"=>format!("s426-{}", self.roots.len()), "hook_event_name"=>"SessionStart",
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
    fn registered(&self, root: &Path) -> bool {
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
    fn stop(&self, root: &Path) {
        let out = self
            .env(env!("CARGO_BIN_EXE_squeal"), root)
            .arg("stop")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(!self.registered(root));
    }
    fn registry(&self) -> PathBuf {
        self.home.join("squeal/remote-machines.json")
    }
    fn write(&self, rows: Vec<Value>) {
        let value = object!("v"=>1, "machines"=>rows);
        fs::write(self.registry(), to_string(&value)).unwrap();
    }
    fn rows(&self) -> Vec<Value> {
        let text = fs::read_to_string(self.registry()).unwrap();
        parse(&text).unwrap()["machines"]
            .as_array()
            .unwrap()
            .to_vec()
    }
    fn pools(&self, args: &[&str], runtime: &Path) -> Output {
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
    fn held(&self, runtime: &Path) -> Vec<(String, bool)> {
        let out = self.pools(&["list", "--json"], runtime);
        assert!(out.status.success(), "{out:?}");
        let v = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        let mut held = vec![];
        for kind in ["slots", "machines"] {
            for row in v[kind].as_array().unwrap() {
                let id = row["id"].as_str().unwrap().to_owned();
                held.push((id, row["leaseHeld"].as_bool().unwrap()));
            }
        }
        held
    }
    fn prune(&self) -> String {
        let out = self.pools(&["prune"], &self.home);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn released(&self) -> String {
        fs::read_to_string(self.home.join("log")).unwrap_or_default()
    }
}

impl Host {
    /// Wait until no process holds the clone's lifetime lock.
    fn idle(&self) {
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
fn names(dir: &Path) -> Vec<String> {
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

fn lease(root: &Path, at: i64) -> Value {
    let id = worktree_id_for(root).unwrap_or_else(|_| "0".repeat(16));
    object!("worktreeId"=>id,"worktreeRoot"=>root.to_str().unwrap(),"scope"=>machine_scope(),"leaseSeenAt"=>at)
}
fn slot(root: &Path, index: i64, at: i64) -> Value {
    let lease = lease(root, at);
    object!("scope"=>machine_scope(),"provider"=>"slot","id"=>format!("slot:local:{index}"),
    "worktreeId"=>lease["worktreeId"].clone(),"worktreeRoot"=>root.to_str().unwrap(),"repositoryKey"=>"/repo",
    "pool"=>"local","slotIndex"=>index,"destination"=>"","sshArgs"=>Vec::<Value>::new(),"places"=>object!(),
    "capabilities"=>object!(),"status"=>"awake","createdAt"=>0,"lastUsedAt"=>at,"lease"=>lease)
}
/// A shareable guest of the keep-0 pool: unleased, a prune evicts it.
fn guest(root: &Path, id: &str, at: i64) -> Value {
    let lease = lease(root, at);
    object!("scope"=>machine_scope(),"provider"=>"command","id"=>id,
    "worktreeId"=>lease["worktreeId"].clone(),"worktreeRoot"=>root.to_str().unwrap(),"repositoryKey"=>"/repo",
    "pool"=>"cloud","template"=>"vm","destination"=>"host","sshArgs"=>Vec::<Value>::new(),"places"=>object!(),
    "capabilities"=>object!("sleepOnIdle"=>true),"status"=>"awake","createdAt"=>0,"lastUsedAt"=>at,"lease"=>lease)
}
/// Each record's id and lease: its owner and heartbeat.
fn leases<'a>(rows: impl IntoIterator<Item = &'a Value>) -> Vec<(Value, Value)> {
    rows.into_iter()
        .map(|r| (r["id"].clone(), r["lease"].clone()))
        .collect()
}
fn pair(id: &str, held: bool) -> (String, bool) {
    (id.to_owned(), held)
}

#[test]
fn native_registrations_hold_their_leases_until_the_owner_departs() {
    let mut host = Host::new();
    host.clone();
    let main = host.root.clone();
    let sibling = host.sibling("sibling");
    host.register(&main);
    host.register(&sibling);
    let legacy = main.join(".git/squeal/locks");
    for root in [&main, &sibling] {
        let id = worktree_id_for(root).unwrap();
        assert!(!legacy.join(format!("{id}.sqlite")).exists());
    }
    let rows = vec![
        slot(&main, 0, FRESH),
        slot(&sibling, 1, FRESH),
        guest(&main, "cmd:main", FRESH),
        guest(&sibling, "cmd:sibling", FRESH),
    ];
    host.write(rows.clone());
    let state = main.join(".git/squeal");
    let files = names(&state);
    let all_held = vec![
        pair("slot:local:0", true),
        pair("slot:local:1", true),
        pair("cmd:main", true),
        pair("cmd:sibling", true),
    ];
    assert_eq!(host.held(&host.home), all_held);
    // Another runtime directory finds no socket; the clone's lifetime lock is
    // still held, so the fresh heartbeat decides.
    let elsewhere = host.home.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(host.held(&elsewhere), all_held);
    // Only the client's private socket directory, as every native client makes.
    assert_eq!(names(&elsewhere), ["squeal"]);
    assert!(names(&elsewhere.join("squeal")).is_empty());
    host.prune();
    assert_eq!(leases(&host.rows()), leases(&rows));
    assert_eq!(host.released(), "");
    assert!(!legacy.exists());
    assert_eq!(names(&state), files);

    // The main worktree departs while its sibling keeps the clone daemon live.
    host.stop(&main);
    assert!(host.registered(&sibling));
    assert_eq!(
        host.held(&host.home),
        vec![
            pair("slot:local:0", false),
            pair("slot:local:1", true),
            pair("cmd:main", false),
            pair("cmd:sibling", true),
        ]
    );
    host.prune();
    assert_eq!(host.released(), "release:main\n");
    assert_eq!(leases(&host.rows()), leases([&rows[1], &rows[3]]));

    // The last root departs and the clone daemon exits: no socket, both
    // clone locks free, so even a fresh heartbeat is released.
    host.stop(&sibling);
    host.roots.clear();
    host.idle();
    // `squeal stop` left its marks; from here only the probes run.
    let files = names(&state);
    assert_eq!(
        host.held(&host.home),
        vec![pair("slot:local:1", false), pair("cmd:sibling", false)]
    );
    host.prune();
    assert_eq!(host.released(), "release:main\nrelease:sibling\n");
    assert!(host.rows().is_empty());
    assert_eq!(names(&state), files);
}

#[test]
fn an_unlocatable_root_keeps_a_fresh_lease_and_loses_a_stale_one() {
    let host = Host::new();
    let gone = host.home.join("gone");
    // A clone no daemon ever served, and a directory no clone checks out:
    // both owners are confirmed absent, so a fresh heartbeat is no hold.
    host.clone();
    let plain = host.home.join("plain");
    fs::create_dir(&plain).unwrap();
    let rows = vec![
        slot(&gone, 0, FRESH),
        slot(&host.home.join("gone-too"), 1, STALE),
        slot(&host.root, 2, FRESH),
        slot(&plain, 3, FRESH),
        guest(&gone, "cmd:fresh", FRESH),
        guest(&host.home.join("gone-too"), "cmd:stale", STALE),
    ];
    host.write(rows.clone());
    assert_eq!(
        host.held(&host.home),
        vec![
            pair("slot:local:0", true),
            pair("slot:local:1", false),
            pair("slot:local:2", false),
            pair("slot:local:3", false),
            pair("cmd:fresh", true),
            pair("cmd:stale", false),
        ]
    );
    host.prune();
    assert_eq!(host.released(), "release:stale\n");
    assert_eq!(leases(&host.rows()), leases([&rows[0], &rows[4]]));
    assert!(!gone.exists());
    assert!(!host.root.join(".git/squeal").exists());
    assert!(names(&plain).is_empty());
}
