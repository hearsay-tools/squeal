use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
pub fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .current_dir(root)
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("PATH", "/usr/bin:/bin")
            .status()
            .unwrap()
            .success()
    );
}

pub fn repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    git(&root, &["init", "-q"]);
    fs::write(root.join("tracked"), "ok").unwrap();
    git(&root, &["add", "."]);
    git(
        &root,
        &[
            "-c",
            "user.email=t@example.org",
            "-c",
            "user.name=T",
            "commit",
            "-qm",
            "init",
        ],
    );
    tmp
}

#[track_caller]
pub fn wait(mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
}
