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

pub fn git(dir: &Path, args: &[&str]) {
    let (exit, _) = run(
        Command::new("/bin/sh")
            .current_dir(dir)
            .args([
                "-c",
                "umask 077; exec /usr/bin/git \"$@\"",
                "git",
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args),
        "",
    );
    assert_eq!(exit, 0, "git fixture");
}

pub struct Call {
    child: Child,
    out: File,
    err: File,
    deadline: Instant,
}

pub struct Output {
    pub code: i32,
    pub out: String,
    pub err: String,
}

fn capture(mut f: File) -> String {
    f.rewind().unwrap();
    let mut s = String::new();
    f.take(2_097_153).read_to_string(&mut s).unwrap();
    assert!(s.len() <= 2_097_152, "capture limit exceeded");
    s
}

impl Call {
    pub fn spawn(cmd: &mut Command, input: &str, lose_output: bool) -> Self {
        let mut stdin = tempfile::tempfile().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        stdin.rewind().unwrap();
        let out = tempfile::tempfile().unwrap();
        let err = tempfile::tempfile().unwrap();
        let stdout = if lose_output {
            Stdio::piped()
        } else {
            out.try_clone().unwrap().into()
        };
        let child = cmd
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("PATH", "/usr/bin:/bin")
            .stdin(stdin)
            .stdout(stdout)
            .stderr(err.try_clone().unwrap())
            .spawn()
            .unwrap();
        Self {
            child,
            out,
            err,
            deadline: Instant::now() + Duration::from_secs(35),
        }
    }

    pub fn disconnect(&mut self) {
        assert!(
            self.child.try_wait().unwrap().is_none(),
            "hook already gone"
        );
        drop(self.child.stdout.take().expect("dedicated stdout reader"));
    }

    pub fn finish(mut self) -> Output {
        loop {
            if let Some(exit) = self.child.try_wait().unwrap() {
                return Output {
                    code: exit.code().expect("command signaled"),
                    out: capture(self.out),
                    err: capture(self.err),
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
    let result = Call::spawn(cmd, input, false).finish();
    (result.code, result.out)
}

// The shell passes through the *original* lifetime descriptor and execs the
// real daemon. No daemon can answer Prepare until the test releases this FIFO.
const BARRIER: &str = r#"#!/bin/sh
set -eu
umask 077
base=${0%/*}
[ "$1" = serve-inherited ]
printf '%s\n' "$$" >> "$base/launches"
read -r go < "$base/gate"
[ "$go" = serve ]
exec "$base/dev" "$@"
"#;

pub struct Launcher {
    pub path: PathBuf,
    log: PathBuf,
    gate: File,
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
        let log = base.join("launches");
        File::create_new(&log).unwrap();
        Self { path, log, gate }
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
    }
}
