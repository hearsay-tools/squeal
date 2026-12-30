use rusqlite::Connection;
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

mod blocks;
mod bounds;
mod busy_register;
mod busy_store;
#[cfg(target_os = "linux")]
mod cut_off;
mod damaged;
mod gone;
mod handoff;
mod held_stop;
mod leaving;
mod leaving_run;
mod native_lock;
mod other_version;
mod overlap;
mod ready_meanwhile;
#[cfg(target_os = "linux")]
mod remade;
mod slow_copy;
mod stable_alive;
#[cfg(target_os = "linux")]
mod unreachable;

struct Repo {
    temp: tempfile::TempDir,
    root: PathBuf,
    dir: PathBuf,
    id: String,
}
impl Repo {
    fn new() -> Self {
        let temp = tempfile::tempdir_in("/tmp").unwrap();
        let root = temp.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        let id = squeal_store::layout::worktree_id_for(&root).unwrap();
        let dir = root.join(".git/squeal");
        let repo = Self {
            temp,
            root,
            dir,
            id,
        };
        repo.git(&["init", "-q"]);
        fs::write(repo.root.join("squeal.config.json"), "{}").unwrap();
        repo
    }
    fn cmd(&self, bin: &str) -> Command {
        let mut cmd = Command::new(bin);
        let home = self.temp.path().canonicalize().unwrap();
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &home)
            .env("TMPDIR", &home)
            .env("XDG_RUNTIME_DIR", &home)
            .current_dir(&self.root);
        cmd
    }
    fn git(&self, args: &[&str]) {
        assert!(self.cmd("git").args(args).status().unwrap().success());
    }
    fn cli(&self) -> Command {
        self.cmd(env!("CARGO_BIN_EXE_squeal"))
    }
    fn run(&self, args: &[&str], code: i32) -> Output {
        let out = self.cli().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
        out
    }
    /// A hook of the session `s` here.
    fn hook(&self, event: &str) {
        self.hook_of("s", event)
    }
    fn hook_of(&self, session: &str, event: &str) {
        let name = match event {
            "SessionStart" => "session-start",
            "SessionEnd" => "session-end",
            _ => "post-tool-use",
        };
        let mut hook = self
            .cli()
            .args(["hook", "claude-code", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let input = squeal_json::to_string(&squeal_json::object! {
            "hook_event_name" => event, "source" => "startup", "session_id" => session,
            "tool_name" => "Bash", "tool_input" => squeal_json::object! {"command" => "true"},
            "cwd" => self.root.to_str().unwrap()
        });
        let mut stdin = hook.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        assert!(hook.wait().unwrap().success());
    }
    fn mark(&self) -> PathBuf {
        self.dir.join(format!("locks/{}.sqlite.stopped", self.id))
    }
    fn db(&self) -> Connection {
        Connection::open(self.dir.join("store.sqlite")).unwrap()
    }
    fn layout(&self) -> Option<Scratch> {
        Scratch::open_live_in(&self.root, self.root.parent().map(Into::into)).ok()
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        let end = Instant::now() + Duration::from_secs(3);
        if let Some(s) = self.layout()
            && let Ok(owner) = socket::ping(&s, end)
        {
            let _ = socket::call(&s, &owner, &Request::Shutdown, end);
        }
    }
}
#[test]
fn usage() {
    let r = Repo::new();
    for (args, usage) in [
        (&["start", "--bad"][..], "start [root]"),
        (&["stop", "--at"], "stop --at <commit>"),
        (&["remove", "--bad"], "remove [--config]"),
    ] {
        let out = r.run(args, 2);
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!("usage: squeal {usage}\n")
        );
    }
    assert!(!r.dir.exists());
}
#[test]
fn live_start_join_stop_and_remove() {
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    assert!(r.mark().exists());
    assert_eq!(
        r.db()
            .query_row("pragma user_version", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    for word in ["spawned", "alive"] {
        let out = r.run(&["start", "."], 0);
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(
            text.starts_with(&format!(
                "Squeal daemon {word} for {}\n\nRevision:",
                r.root.display()
            )),
            "{text}"
        );
        assert!(!r.mark().exists());
    }
    let s = r.layout().unwrap();
    let sock = s.socket().unwrap();
    assert!(sock.exists());
    r.run(&["stop"], 0);
    assert!(!sock.exists());
    assert!(r.mark().exists());
    r.run(&["start"], 0);
    r.run(&["remove"], 0);
    assert!(!sock.exists() && !r.dir.exists());
    let config = r.root.join("squeal.config.json");
    assert!(config.is_file());
    r.run(&["remove", "--config"], 0);
    assert!(!config.exists());
}

#[test]
fn commit_stop_only_removes_the_verified_checkout() {
    let r = Repo::new();
    let bad = r.run(&["stop", "--at", "HEAD"], 2);
    assert!(
        String::from_utf8_lossy(&bad.stderr)
            .starts_with("squeal stop --at: HEAD names no commit here:")
    );
    r.git(&["add", "."]);
    r.git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "init",
    ]);
    let hash = String::from_utf8(
        r.cmd("git")
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let hash = hash.trim();
    assert_eq!(
        String::from_utf8(r.run(&["stop", "--at", "HEAD"], 0).stdout).unwrap(),
        format!("No commit worktree at {}\n", &hash[..12])
    );
    let folder = r.dir.join(format!("checkouts/commit-{hash}-env"));
    let tree = folder.join("tree");
    fs::create_dir_all(&folder).unwrap();
    r.git(&[
        "worktree",
        "add",
        "--detach",
        "-q",
        tree.to_str().unwrap(),
        "HEAD",
    ]);
    let marker = squeal_json::object! {"v"=>1,"owner"=>squeal_json::object!{"pid"=>i32::MAX as i64},"commit"=>hash,"createdAt"=>100,"commonDir"=>r.dir.parent().unwrap().to_str().unwrap(),"fingerprint"=>"env"};
    fs::write(folder.join("marker.json"), squeal_json::to_string(&marker)).unwrap();
    r.run(&["stop", "--at", "HEAD"], 1);
    assert!(tree.exists());
    r.git(&[
        "worktree",
        "lock",
        "--reason",
        "squeal",
        tree.to_str().unwrap(),
    ]);
    r.run(&["start", tree.to_str().unwrap()], 0);
    let sock = r.layout().unwrap().socket().unwrap();
    assert!(sock.exists());
    let stop = r.run(&["stop", "--at", "HEAD"], 0);
    assert!(String::from_utf8_lossy(&stop.stdout).starts_with("Commit daemon stopped at "));
    assert!(!sock.exists());
    assert!(!folder.exists());
    assert!(r.root.join("squeal.config.json").exists());
}
#[test]
fn refuses_linked_state_and_config_before_deleting_anything() {
    let r = Repo::new();
    let config = r.root.join("squeal.config.json");
    let outside = r.temp.path().join("outside");
    fs::rename(&config, &outside).unwrap();
    std::os::unix::fs::symlink(&outside, &config).unwrap();
    fs::create_dir(&r.dir).unwrap();
    r.run(&["remove", "--config"], 1);
    assert!(r.dir.exists());
    std::os::unix::fs::symlink(&outside, r.dir.join("store.sqlite")).unwrap();
    r.run(&["remove"], 1);
    assert!(r.dir.exists());
    assert_eq!(fs::read_to_string(outside).unwrap(), "{}");
}
