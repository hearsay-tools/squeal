#![cfg(all(feature = "daemon-allocator", feature = "dev-harness"))]

mod handoff;

#[cfg(target_os = "linux")]
use std::{
    io::{Read, Seek, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

// Regular files keep the driver deadline independent of pipe capacity and EOF
// (including a broken launcher accidentally passing the output fd to a daemon).
#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
use crate::common::git;

#[path = "../common/repo.rs"]
mod seed;
use seed::repo;

use crate::CHILDREN;

#[cfg(target_os = "linux")]
mod children;
#[cfg(target_os = "linux")]
mod fixture;
#[cfg(target_os = "linux")]
mod proof;
