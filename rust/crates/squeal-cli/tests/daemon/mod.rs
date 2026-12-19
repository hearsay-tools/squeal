use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

struct Repo {
    _temp: tempfile::TempDir,
    root: PathBuf,
    runtime: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let runtime = temp.path().canonicalize().unwrap();
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        let root = runtime.join("repo");
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o775)).unwrap();
        let repo = Self {
            _temp: temp,
            root,
            runtime,
        };
        assert!(
            repo.command("git")
                .args(["init", "-q"])
                .status()
                .unwrap()
                .success()
        );
        repo
    }

    fn command(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.runtime)
            .env("TMPDIR", &self.runtime)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .current_dir(&self.root);
        cmd
    }

    fn cli(&self) -> Command {
        self.command(env!("CARGO_BIN_EXE_squeal"))
    }
}

#[test]
fn rejects_symlinked_live_file() {
    let repo = Repo::new();
    let dir = repo.root.join(".git/squeal");
    fs::create_dir(&dir).unwrap();
    let target = repo.runtime.join("target");
    fs::write(&target, b"untouched").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("store.sqlite")).unwrap();
    let output = repo.cli().args(["daemon", "."]).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(fs::read(target).unwrap(), b"untouched");
}

use rusqlite::Connection;
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Lifecycle, Pong, Request},
};
use std::time::{Duration, Instant};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(8)
}

impl Repo {
    fn ready(&self) -> (Scratch, Pong) {
        let by = end();
        loop {
            if let Ok(layout) = Scratch::open_live_in(&self.root, Some(self.runtime.clone()))
                && let Ok(owner) = socket::ping(&layout, by)
                && owner.lifecycle == Lifecycle::Ready
            {
                return (layout, owner);
            }
            assert!(Instant::now() < by, "not ready");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn call(layout: &Scratch, owner: &Pong, request: Request) -> squeal_json::Value {
    socket::call(layout, owner, &request, end())
        .unwrap()
        .unwrap()
}

#[test]
fn foreground_preserves_v1_results_and_completes_only_lazy_objects() {
    let repo = Repo::new();
    let dir = repo.root.join(".git/squeal");
    fs::create_dir_all(dir.join("runs")).unwrap();
    fs::write(dir.join("daemon-old.lock"), b"old").unwrap();
    let path = dir.join("store.sqlite");
    let db = Connection::open(&path).unwrap();
    let schema = include_str!("../../../../../test/contracts/store/schema.sql")
        .split("\n-- database: ")
        .nth(1)
        .unwrap()
        .split_once('\n')
        .unwrap()
        .1;
    db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL;")
        .unwrap();
    db.execute_batch(schema).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL; DROP TABLE import_files; ALTER TABLE checks ADD COLUMN runner TEXT;
        INSERT INTO results (check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
        VALUES (7,'saved','pass',1,'old',1,0,'run',2,2);").unwrap();
    let mut child = repo
        .cli()
        .args(["daemon", ".", "--await-lock", "100"])
        .spawn()
        .unwrap();
    let (layout, owner) = repo.ready();
    let socket = layout.socket().unwrap();
    assert_eq!(
        socket,
        repo.runtime
            .join(format!("squeal/squeal-{}.sock", layout.clone_id()))
    );
    assert_eq!(
        socket.metadata().unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(dir.join("daemon-launch.lock").exists() && dir.join("daemon-lifetime.lock").exists());
    assert!(!dir.join("development-v1").exists());
    let stats = call(&layout, &owner, Request::Stats);
    assert_eq!(stats["allocator"]["dirtyDecayMs"], 1000);
    assert_eq!(stats["roots"].as_array().unwrap().len(), 1);
    assert!(repo.cli().args(["daemon", "."]).status().unwrap().success());
    assert_eq!(repo.ready().1, owner);
    assert_eq!(
        call(&layout, &owner, Request::Shutdown)["drained"].as_bool(),
        Some(true)
    );
    assert!(child.wait().unwrap().success());
    assert!(!socket.exists());
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("SELECT outcome FROM results WHERE key='saved'", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        "pass"
    );
    db.prepare("SELECT * FROM import_files").unwrap();
}
