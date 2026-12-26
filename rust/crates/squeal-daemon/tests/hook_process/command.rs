//! No inherited user settings, stdout logs, or dependence on a pipe closing at daemon exit.
use rustix::fs::{CWD, Mode, mkfifoat};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, Write},
    os::unix::fs::{OpenOptionsExt, symlink},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub const DEV: &str = env!("CARGO_BIN_EXE_squeal-dev");

pub fn executable(name: &str) -> PathBuf {
    let p = PathBuf::from(std::env::var_os(name).expect(name));
    assert!(p.is_absolute(), "{name} must be absolute");
    p.canonicalize().unwrap()
}

pub use crate::common::git;

pub enum Sink {
    Capture,
    Disconnect,
    Broken,
    /// Capture stdout only. Output.err is empty, not evidence of silence.
    BrokenStderr,
}

pub struct Call {
    child: Child,
    out: Option<File>,
    err: File,
    deadline: Instant,
}

pub struct Output {
    pub code: i32,
    pub out: Option<String>,
    pub err: String,
}

fn capture(mut f: File) -> String {
    f.rewind().unwrap();
    let mut s = String::new();
    f.take(2_097_153).read_to_string(&mut s).unwrap();
    assert!(s.len() <= 2_097_152, "capture limit exceeded");
    s
}

/// What a hook said on stderr. A development layout has no log file, so what a
/// slow disk writes to the log comes out there too (`src/scratch/slow.rs`).
fn said(f: File) -> String {
    let slow = |line: &str| {
        line.strip_prefix("squeal daemon: ").is_some_and(|l| {
            ["long write: ", "long clean-up: ", "slow start: "]
                .iter()
                .any(|p| l.starts_with(p))
        })
    };
    let all = capture(f);
    all.split_inclusive('\n').filter(|l| !slow(l)).collect()
}

impl Call {
    pub fn spawn(cmd: &mut Command, input: &str, sink: Sink, home: Option<&Path>) -> Self {
        let mut stdin = tempfile::tempfile_in("/tmp").unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        stdin.rewind().unwrap();
        let mut out = None;
        let err = tempfile::tempfile_in("/tmp").unwrap();
        let broken = || {
            let (reader, writer) = std::io::pipe().unwrap();
            drop(reader);
            Stdio::from(writer)
        };
        let stderr = if matches!(sink, Sink::BrokenStderr) {
            broken()
        } else {
            err.try_clone().unwrap().into()
        };
        let stdout = match sink {
            Sink::Capture | Sink::BrokenStderr => {
                let file = tempfile::tempfile_in("/tmp").unwrap();
                out = Some(file.try_clone().unwrap());
                file.into()
            }
            Sink::Disconnect => Stdio::piped(),
            Sink::Broken => broken(),
        };
        cmd.env_clear();
        if let Some(home) = home {
            cmd.env("HOME", home).env("TMPDIR", home);
        }
        if cmd.get_current_dir().is_none() {
            cmd.current_dir("/"); // version probe from live::linked
        }
        let child = cmd
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("PATH", "/usr/bin:/bin")
            .stdin(stdin)
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .unwrap();
        Self {
            child,
            out,
            err,
            deadline: Instant::now() + Duration::from_secs(35),
        }
    }

    #[track_caller]
    pub fn assert_running(&mut self) {
        if let Some(exit) = self.child.try_wait().unwrap() {
            let out = self.out.take().map(capture);
            let err = capture(self.err.try_clone().unwrap());
            panic!("hook already gone: {exit}, out={out:?} err={err:?}");
        }
    }

    pub fn disconnect(&mut self) {
        self.assert_running();
        drop(self.child.stdout.take().expect("dedicated stdout reader"));
    }

    pub fn finish(mut self) -> Output {
        loop {
            if let Some(exit) = self.child.try_wait().unwrap() {
                return Output {
                    code: exit.code().expect("command signaled"),
                    out: self.out.map(capture),
                    err: said(self.err),
                };
            }
            if Instant::now() >= self.deadline {
                self.child.kill().unwrap();
                panic!("command deadline");
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

pub fn run(cmd: &mut Command, input: &str) -> (i32, String) {
    let result = Call::spawn(cmd, input, Sink::Capture, None).finish();
    (result.code, result.out.unwrap())
}

// The shell passes through the *original* lifetime descriptor and execs the
// real daemon. No daemon can answer Prepare until the test releases this FIFO.
// `held` adds the daemon's own hold after bind, before the writers (032-455).
const BARRIER: &str = r#"#!/bin/bash
set -eu
base=${0%/*}
if [ "$1" = private-pair ]; then exec "$base/dev" "$@"; fi
[ "$1" = serve-inherited ]
printf '%s\n' "$$" >> "$base/launches"
read -r -t 5 go <> "$base/gate"
case $go in
serve) exec "$base/dev" "$@" ;;
held) exec "$base/dev" "$@" --held "$base/bound" ;;
esac
exit 1
"#;

pub struct Launcher {
    pub path: PathBuf,
    log: PathBuf,
    gate: File,
    bound: File,
    /// When the test saw each launch and released it, for failure messages.
    marks: std::sync::Mutex<Vec<(&'static str, Instant)>>,
}

impl Launcher {
    pub fn new(base: &Path) -> Self {
        let path = base.join("launch");
        symlink(DEV, base.join("dev")).unwrap();
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o700)
            .open(&path)
            .unwrap()
            .write_all(BARRIER.as_bytes())
            .unwrap();
        let fifo = base.join("gate");
        mkfifoat(CWD, &fifo, Mode::RUSR | Mode::WUSR).unwrap();
        let gate = OpenOptions::new()
            .read(true)
            .write(true)
            .open(fifo)
            .unwrap();
        let bound = base.join("bound");
        mkfifoat(CWD, &bound, Mode::RUSR | Mode::WUSR).unwrap();
        let bound = OpenOptions::new()
            .read(true)
            .write(true)
            .open(bound)
            .unwrap();
        let log = base.join("launches");
        File::create_new(&log).unwrap();
        Self {
            path,
            log,
            gate,
            bound,
            marks: Default::default(),
        }
    }

    pub fn log(&self) -> &Path {
        &self.log
    }

    /// The test's own hold on the launch, relative to `since` (hook entry).
    pub fn marks(&self, since: Instant) -> Vec<String> {
        let marks = self.marks.lock().unwrap();
        let at = |t: Instant| t.saturating_duration_since(since);
        marks
            .iter()
            .map(|(m, t)| format!("{m} {:?}", at(*t)))
            .collect()
    }

    pub fn launches(&self) -> Vec<i64> {
        fs::read_to_string(&self.log)
            .unwrap()
            .lines()
            .map(|n| n.parse().unwrap())
            .collect()
    }

    pub fn release(&self) {
        (&self.gate).write_all(b"serve\n").unwrap();
        self.marks
            .lock()
            .unwrap()
            .push(("released", Instant::now()));
    }
    /// Admit the launch, which then holds after bind, before the writers,
    /// until `bound`. Unreleased, the daemon exits 30 s after bind.
    pub fn release_held(&self) {
        (&self.gate).write_all(b"held\n").unwrap();
        self.marks
            .lock()
            .unwrap()
            .push(("released held", Instant::now()));
    }
    pub fn bound(&self) {
        (&self.bound).write_all(b"r").unwrap();
        self.marks.lock().unwrap().push(("bound", Instant::now()));
    }
    pub fn wait(&self, n: usize, call: &mut Call) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.launches().len() < n {
            assert!(
                call.child.try_wait().unwrap().is_none(),
                "hook exited before launch"
            );
            assert!(Instant::now() < deadline, "no launch");
            thread::sleep(Duration::from_millis(2));
        }
        self.marks.lock().unwrap().push(("seen", Instant::now()));
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_pair_bypasses_only_the_inherited_launch_gate() {
    use squeal_daemon::{
        invocation::native::{Client, Error, Target},
        socket::{Settings, native::Operation},
    };
    use squeal_hooks::{Action, Event, Harness, Hook, Prepare};

    super::fixture::with_clone(|pair| {
        let root = &pair.roots[0];
        let client = Client {
            scratch: pair.scratch.clone(),
            settings: Settings {
                root: root.path.clone(),
                home: super::layout::home(root),
                git: "/usr/bin/git".into(),
                node: root.node.clone(),
                bundle: Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../plugins/claude-code/dist/cli/squeal.mjs")
                    .canonicalize()
                    .unwrap(),
                env: [("PATH".into(), "/usr/bin:/bin".into())].into(),
            },
            anchor: root.path.clone(),
            dev: pair.launcher.path.clone(),
            target: Target::Absent,
            deadline: Instant::now() + Duration::from_secs(2),
        };
        let hook = Hook {
            harness: Harness::ClaudeCode,
            session: "fixture".into(),
            agent: "main".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: None,
                started_ms: 123,
                process: None,
                command: "squeal".into(),
                skill: None,
                event: Event::Wait { timeout_ms: 5000 },
            })),
        };
        // Require an actual framed response (151 initially refuses), not EOF.
        let reply = client.prelude(Operation::Preflight, hook, &false.into());
        assert!(matches!(reply, Ok(_) | Err(Error::Refused(_))));
        assert!(pair.launcher.launches().is_empty());
        let live = super::empty_start(pair);
        pair.shutdown(live);
    });
}
