//! 032-446 (ADR 0006 decision 6): a stable hook, waiter or command already
//! running keeps its old code after the switch. `squeal update` refuses while
//! one runs, changes nothing, names it in `--check` without changing stdout,
//! and switches once it has ended. The final check's gate and restore are
//! unit-tested in update/install.rs; install.sh's test drives a late arrival.
mod containers;
use super::*;
use std::{
    path::PathBuf,
    process::{Child, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

// A loaded stable entry: it marks itself loaded, then holds until released.
// With CALL it is a stable command running the updater.
const HELD: &str = r#"import { existsSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
const { LOADED, GO, CALL } = process.env;
if (CALL) { const [cmd, ...args] = JSON.parse(CALL); process.exit(spawnSync(cmd, args, { stdio: "inherit" }).status); }
writeFileSync(LOADED, "");
for (const until = Date.now() + 60000; !existsSync(GO) && Date.now() < until; )
  await new Promise((r) => setTimeout(r, 20));
"#;
// The native stub. Its Codex stop-slow holds, as a slow native hook does. It
// ends by itself after a minute or without its HOME: its parent can go first.
const NATIVE: &str = r#"if [ "$3" = stop-slow ] && [ -n "${GO-}" ]; then
  : > "$LOADED"; i=0
  while [ ! -e "$GO" ] && [ -d "$HOME" ] && [ $i -lt 3000 ]; do sleep 0.02; i=$((i+1)); done
fi
echo native "$@""#;

struct Held {
    child: Child,
    go: PathBuf,
}
impl Held {
    fn pid(&self) -> u32 {
        self.child.id()
    }
    fn release(mut self) {
        fs::write(&self.go, "").unwrap();
        self.child.wait().unwrap();
    }
}
impl Drop for Held {
    fn drop(&mut self) {
        let _ = fs::write(&self.go, "");
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Fixture {
    tmp: tempfile::TempDir,
    plugin: PathBuf,
    codex: PathBuf,
    held: usize,
}
impl Fixture {
    fn new() -> Self {
        let tmp = temp();
        let home = tmp.path();
        let binary = home.join("squeal");
        fs::write(&binary, fixture::script("0.2.0", NATIVE)).unwrap();
        pack(home, &binary, "0.2.0");
        fs::write(home.join("bin/squeal"), "# squeal-launcher format 10\n").unwrap();
        let plugin = home.join("claude/plugins/cache/hearsay/squeal/0.1.812");
        let codex = home.join("codex/plugins/cache/hearsay/squeal/1.0.4");
        for (path, text) in [
            (plugin.join("hooks/run"), "#!/bin/sh\nexec \"$@\"\n"),
            (plugin.join("dist/session-start.mjs"), HELD),
            (plugin.join("dist/waiter.mjs"), HELD),
            (plugin.join("dist/cli/squeal.mjs"), HELD),
            (codex.join("dist/stop-slow.mjs"), "ts stop-slow"),
        ] {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        }
        fs::set_permissions(plugin.join("hooks/run"), fs::Permissions::from_mode(0o755)).unwrap();
        Self {
            tmp,
            plugin,
            codex,
            held: 0,
        }
    }
    fn home(&self) -> &Path {
        self.tmp.path()
    }
    /// Starts a process and waits until its stable entry has loaded.
    fn hold(&mut self, program: impl AsRef<std::ffi::OsStr>, args: &[&Path]) -> Held {
        self.held += 1;
        let loaded = self.home().join(format!("{}.loaded", self.held));
        let go = self.home().join(format!("{}.go", self.held));
        let child = isolated(self.home(), program)
            .args(args)
            .env("LOADED", &loaded)
            .env("GO", &go)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let held = Held { child, go };
        let until = Instant::now() + Duration::from_secs(15);
        while !loaded.exists() {
            assert!(Instant::now() < until, "{} did not load", held.pid());
            thread::sleep(Duration::from_millis(20));
        }
        held
    }
    fn update(&self, args: &[&str]) -> (Output, f64) {
        let started = Instant::now();
        let out = isolated(self.home(), BIN)
            .arg("update")
            .args(args)
            .output()
            .unwrap();
        (out, started.elapsed().as_secs_f64())
    }
    fn state(&self) -> Vec<Option<Vec<u8>>> {
        let home = self.home();
        [
            home.join("bin/squeal"),
            self.plugin.join("hooks/run"),
            self.codex.join("dist/stop-slow.mjs"),
        ]
        .iter()
        .map(|p| fs::read(p).ok())
        .chain([home
            .join("native/current")
            .read_link()
            .ok()
            .map(|p| p.into_os_string().into_encoded_bytes())])
        .collect()
    }
}
use std::os::unix::fs::PermissionsExt;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn refuses_loaded_hooks_before_the_stop_then_switches_after_they_end() {
    let mut f = Fixture::new();
    let before = f.state();
    let (check, _) = f.update(&["--check"]);
    let runner = f.plugin.join("hooks/run");
    let hook = f.hold(
        &runner,
        &[Path::new("node"), &f.plugin.join("dist/session-start.mjs")],
    );
    // A check names it on stderr and keeps its stdout.
    let (named, _) = f.update(&["--check"]);
    assert!(named.status.success(), "{named:?}");
    assert_eq!(named.stdout, check.stdout);
    let line = format!("PID {}: Squeal 0.1 hook session-start", hook.pid());
    assert!(text(&named.stderr).contains(&line), "{named:?}");
    let (refused, seconds) = f.update(&["--yes"]);
    let stderr = text(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!((4.5..20.0).contains(&seconds), "{seconds}");
    assert!(
        stderr.contains(&line) && stderr.contains("Nothing changed."),
        "{stderr}"
    );
    assert!(!text(&refused.stdout).contains("Activated"), "{refused:?}");
    assert_eq!(f.state(), before);
    hook.release();
    let (done, seconds) = f.update(&["--yes"]);
    assert!(done.status.success(), "{done:?}");
    assert!(seconds < 4.0, "{seconds}");
    assert!(f.home().join("native/current").is_symlink());
}

#[test]
fn refuses_a_waiter_beside_the_caller_never_the_caller_or_data_naming_a_hook() {
    let mut f = Fixture::new();
    let waiter = f.hold("node", &[&f.plugin.join("dist/waiter.mjs")]);
    // A path after -e code is data. Darwin's ps cannot place it: there it counts.
    let data = f.hold(
        "node",
        &[
            Path::new("-e"),
            Path::new(r#"const f=require("node:fs");f.writeFileSync(process.env.LOADED,"");const t=setInterval(()=>f.existsSync(process.env.GO)&&clearInterval(t),20)"#),
            &f.plugin.join("dist/stop.mjs"),
        ],
    );
    // The caller is a stable command, as an updater starting it would be.
    let from = || {
        let call = format!(r#"["{BIN}","update","--yes"]"#);
        isolated(f.home(), "node")
            .arg(f.plugin.join("dist/cli/squeal.mjs"))
            .env("CALL", call)
            .output()
            .unwrap()
    };
    let refused = from();
    let stderr = text(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(
        stderr.contains(&format!("PID {}: Squeal 0.1 idle waiter", waiter.pid())),
        "{stderr}"
    );
    let listed = stderr.matches("PID ").count();
    assert_eq!(
        listed,
        if cfg!(target_os = "linux") { 1 } else { 2 },
        "{stderr}"
    );
    waiter.release();
    data.release();
    let done = from();
    assert!(done.status.success(), "{done:?}");
}

#[test]
fn never_refuses_a_hook_whose_entry_was_already_native() {
    let mut f = Fixture::new();
    let (first, _) = f.update(&["--yes"]);
    assert!(first.status.success(), "{first:?}");
    // A Codex stop-slow forwarder waiting on its native hook.
    let slow = f.hold("node", &[&f.codex.join("dist/stop-slow.mjs")]);
    let (again, seconds) = f.update(&["--yes"]);
    assert!(again.status.success(), "{} {again:?}", slow.pid());
    assert!(seconds < 4.0, "{seconds}");
}
