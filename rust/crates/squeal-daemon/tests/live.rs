#![cfg(feature = "daemon-allocator")]

#[path = "live/handoff.rs"]
mod handoff;

use std::{
    fs,
    io::{Read, Seek, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

// Regular files keep the driver deadline independent of pipe capacity and EOF
// (including a broken launcher accidentally passing the output fd to a daemon).
fn run(cmd: &mut Command, input: &str) -> (i32, String) {
    let mut stdin = tempfile::tempfile().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    stdin.rewind().unwrap();
    let mut out = tempfile::tempfile().unwrap();
    let mut child = cmd
        .env_clear()
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("PATH", "/usr/bin:/bin")
        .stdin(stdin)
        .stdout(Stdio::from(out.try_clone().unwrap()))
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(35);
    loop {
        if let Some(exit) = child.try_wait().unwrap() {
            out.rewind().unwrap();
            let mut text = String::new();
            out.take(65536).read_to_string(&mut text).unwrap();
            return (exit.code().expect("command signaled"), text);
        }
        if Instant::now() >= end {
            child.kill().unwrap();
            std::thread::spawn(move || child.wait());
            panic!("timed out: {cmd:?}");
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn git(dir: &Path, args: &[&str]) {
    let (exit, _) = run(
        Command::new("/bin/sh")
            .current_dir(dir)
            .args(["-c", "umask 077; exec /usr/bin/git \"$@\"", "git"])
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args),
        "",
    );
    assert_eq!(exit, 0, "git {args:?}");
}

fn repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    git(tmp.path(), &["init", "-q", "repo"]);
    let root = tmp.path().join("repo");
    fs::write(root.join("tracked"), "ok").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "init"]);
    tmp
}

// A subreaper adopts only descendants of this test binary. Do not run even
// the handoff fixture's git children concurrently with its waitpid calls.
static CHILDREN: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(target_os = "linux")]
#[path = "live/children.rs"]
mod children;
#[cfg(target_os = "linux")]
#[path = "live/fixture.rs"]
mod fixture;
#[cfg(target_os = "linux")]
#[path = "live/proof.rs"]
mod proof;
