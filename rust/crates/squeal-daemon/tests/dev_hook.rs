//! The private hook is a silent no-op unless explicitly bound to a fixture.
#![cfg(feature = "daemon-allocator")]

use squeal_daemon::{
    consumers::{Key, Slot},
    launch::ServerGuard,
    scratch::Scratch,
    writer::{self, Writers},
};
use squeal_json::{Value, array, object};
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::{Mutex, MutexGuard},
};

// Do not fork another test's process with an open stub writer (ETXTBSY)
// or a lifetime lock that is meant to drop before the next owner binds.
static SERIAL: Mutex<()> = Mutex::new(());

#[test]
fn invalid_entry_is_inert() {
    let _guard = SERIAL.lock().unwrap();
    for args in [
        &[][..],
        &["--scratch", "/missing", "claude", "session-start"],
        &["codex", "pre-tool-use"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_squeal-dev"))
            .arg("hook")
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stdout.is_empty() && output.stderr.is_empty());
    }
}

struct Fixture {
    _tmp: tempfile::TempDir,
    _guard: MutexGuard<'static, ()>,
    root: PathBuf,
    scratch: Scratch,
    file: PathBuf,
    config: Value,
}

fn private(dir: &Path) {
    fs::create_dir(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    assert!(
        Command::new("/bin/sh")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .current_dir(dir)
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .status()
            .unwrap()
            .success()
    );
}

impl Fixture {
    fn new() -> Self {
        let guard = SERIAL.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let root = base.join("main");
        let sessions = base.join("sessions");
        private(&root);
        private(&sessions);
        git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let dev = base.join("squeal-dev");
        let node = base.join("node");
        std::os::unix::fs::symlink(std::env::current_exe().unwrap(), base.join("pair")).unwrap();
        pair::dev(&dev, "");
        fs::write(&node, "#!/bin/sh\n: > \"${0%/*}/probed\"\nexit 1\n").unwrap();
        fs::set_permissions(&node, fs::Permissions::from_mode(0o700)).unwrap();
        let settings = object! {
            "anchor" => root.to_str().unwrap(), "root" => root.to_str().unwrap(),
            "home" => base.to_str().unwrap(), "git" => "/usr/bin/git",
            "node" => node.to_str().unwrap(), "bundle" => node.to_str().unwrap(),
            "env" => object! {"PATH" => "/usr/bin:/bin", "GIT_NO_REPLACE_OBJECTS" => "1"}
        };
        let config = object! {
            "version" => squeal_daemon::VERSION, "sessions" => sessions.to_str().unwrap(),
            "cwd" => root.to_str().unwrap(), "dev" => dev.to_str().unwrap(),
            "command" => "sq", "skill" => Value::Null,
            "process" => array![i64::from(std::process::id())],
            "env" => object! {"CLAUDE_CODE_SESSION_ATTENDED" => "1"},
            "roots" => array![settings]
        };
        let fixture = Self {
            _tmp: tmp,
            _guard: guard,
            root,
            scratch,
            file: base.join("fixture"),
            config,
        };
        fixture.save();
        fixture
    }
    fn save(&self) {
        fs::write(&self.file, squeal_json::to_string(&self.config)).unwrap();
        fs::set_permissions(&self.file, fs::Permissions::from_mode(0o600)).unwrap();
    }
    fn schema(&self) {
        let _guard = ServerGuard::acquire(&self.scratch).unwrap();
        Writers::open(&self.scratch).unwrap().close().unwrap();
    }
    fn spawn(&self, h: &str, name: &str, payload: Value) -> Child {
        let mut child = Command::new(env!("CARGO_BIN_EXE_squeal-dev"))
            .env_clear()
            .current_dir("/")
            .args(["hook", "--scratch"])
            .arg(&self.file)
            .args([h, name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(squeal_json::to_string(&payload).as_bytes());
        child
    }
    fn run(&self, h: &str, name: &str, payload: Value) -> Output {
        self.spawn(h, name, payload).wait_with_output().unwrap()
    }
    fn key(&self, agent: &str) -> Key {
        Key::new(
            &worktree_id_of_real_path(self.root.to_str().unwrap()),
            "s",
            agent,
        )
        .unwrap()
    }
    fn debt(&self, agent: &str) -> Option<(String, bool)> {
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            self.key(agent)
                .resolve(tx)?
                .map(|pin| {
                    Ok((
                        pin.generation().0.clone(),
                        pin.read(tx, Slot::RegistrationOwed)?.primer().unwrap(),
                    ))
                })
                .transpose()
        })
        .unwrap()
    }
    fn marker(&self, name: &str) -> bool {
        self.file.with_file_name(name).exists()
    }
}

fn event(cwd: &Path, source: &str) -> Value {
    object! {
        "session_id" => "s",
        "cwd" => cwd.to_str().unwrap(),
        "hook_event_name" => "SessionStart",
        "source" => source
    }
}
fn silent(out: Output) {
    assert!(
        out.status.success() && out.stderr.is_empty() && out.stdout.is_empty(),
        "{out:?}"
    );
}

fn with(mut value: Value, name: &str, v: impl Into<Value>) -> Value {
    let Value::Object(ref mut obj) = value else {
        panic!()
    };
    obj.insert(name, v);
    value
}

#[path = "dev_hook/desk.rs"]
mod desk;
#[path = "dev_hook/gates.rs"]
mod gates;
#[path = "dev_hook/lifecycle.rs"]
mod lifecycle;
#[path = "dev_hook/pair.rs"]
mod pair;
#[path = "dev_hook/pins.rs"]
mod pins;
