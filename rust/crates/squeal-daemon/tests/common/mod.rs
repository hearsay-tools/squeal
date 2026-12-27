//! Dependencies shared by integration targets and the in-library fault probes.
use std::{
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

// A permissive umask would make even Git metadata group writable. Keep
// identity and config independent of the host and bound the child lifetime.
#[track_caller]
pub fn git(root: &Path, args: &[&str]) {
    let mut child = Command::new("/bin/sh")
        .args(["-c", "umask 077; exec /usr/bin/git \"$@\"", "git"])
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .current_dir(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    // A Mac of the CI can keep every new process waiting for 5 s.
    let by = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "git {args:?} in {root:?}: {status}");
            return;
        }
        if Instant::now() >= by {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("git {args:?} in {root:?} timed out");
        }
        thread::sleep(Duration::from_millis(2));
    }
}
