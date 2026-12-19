use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

struct Repo {
    _temp: tempfile::TempDir,
    root: PathBuf,
    runtime: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let temp = tempfile::tempdir_in("/tmp").unwrap();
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
    fn shutdown(&self) {
        if let Ok(layout) = Scratch::open_live_in(&self.root, Some(self.runtime.clone()))
            && let Ok(owner) = socket::ping(&layout, end())
        {
            let _ = socket::call(&layout, &owner, &Request::Shutdown, end());
        }
    }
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

impl Repo {
    fn hook(&self, h: &str, name: &str, event: &str) -> String {
        use std::{io::Write, process::Stdio};
        let payload = if h == "antigravity" {
            format!(
                concat!(
                    "{{\n",
                    "  \"cwd\": \".\",\n",
                    "  \"conversationId\": \"{h}\",\n",
                    "  \"hookEventName\": \"{event}\"\n",
                    "}}"
                ),
                h = h,
                event = event,
            )
        } else {
            format!(
                concat!(
                    "{{\n",
                    "  \"cwd\": \".\",\n",
                    "  \"session_id\": \"{h}\",\n",
                    "  \"hook_event_name\": \"{event}\",\n",
                    "  \"source\": \"startup\"\n",
                    "}}"
                ),
                h = h,
                event = event,
            )
        };
        let mut child = self
            .cli()
            .args(["hook", h, name])
            .env("SQUEAL_HOOK_DEBUG", "1")
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .env("SQUEAL_WAITER_TIMEOUT_MS", "50")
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
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{h}/{name}: {output:?}"
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

#[test]
fn native_hooks_share_detached_clone() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let mut first = None;
    for h in ["claude-code", "codex", "antigravity"] {
        let start = repo.hook(h, "session-start", "SessionStart");
        let (layout, owner) = repo.ready();
        assert_eq!(first.get_or_insert_with(|| owner.clone()), &owner);
        assert!(start.contains("SQUEAL"), "{h} {start:?}");
        let stats = call(&layout, &owner, Request::Stats);
        assert_eq!(stats["roots"].as_array().unwrap().len(), 1, "{stats:?}");
        if h == "antigravity" {
            repo.hook(h, "pre-invocation", "PreInvocation");
        } else {
            repo.hook(h, "post-tool-use", "PostToolUse");
        }
        repo.hook(h, "stop", "Stop");
        repo.hook(h, "stop-slow", "Stop");
        if h == "claude-code" {
            repo.hook(h, "waiter", "SessionStart");
        }
        if h != "antigravity" {
            repo.hook(h, "session-end", "SessionEnd");
        }
    }
    let (layout, owner) = repo.ready();
    let linked = repo.runtime.join("sibling");
    assert!(
        repo.command("git")
            .args(["worktree", "add", "--detach", "-q"])
            .arg(&linked)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        repo.cli()
            .arg("daemon")
            .arg(&linked)
            .status()
            .unwrap()
            .success()
    );
    let sibling = Scratch::open_live_in(&linked, Some(repo.runtime.clone())).unwrap();
    assert_eq!(socket::ping(&sibling, end()).unwrap(), owner);
    assert_eq!(
        call(&layout, &owner, Request::Stats)["roots"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        call(&layout, &owner, Request::Shutdown)["drained"].as_bool(),
        Some(true)
    );
}
impl Drop for Repo {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub(crate) fn seed(root: &std::path::Path, home: &std::path::Path) {
    fs::write(
        root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(
        root.join("x.test.mjs"),
        "import test from 'node:test'; test('pass',()=>{});",
    )
    .unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    for args in [
        vec!["add", "."],
        vec![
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
                .env("HOME", home)
                .current_dir(root)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
}
