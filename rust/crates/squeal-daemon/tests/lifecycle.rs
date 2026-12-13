use squeal_daemon::{consumers, launch::ServerGuard, lifecycle, scratch::Scratch, writer::Writers};
use squeal_hooks::{Harness, Hook, Lifecycle, LifecycleReply, Origin};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .current_dir(root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .status()
            .unwrap()
            .success()
    );
}

fn fixture() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, scratch)
}

fn start(source: &str) -> Hook<Lifecycle> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some(source.into()),
            },
        },
    }
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

#[test]
fn zero_byte_init_is_not_a_prior_store() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let result = lifecycle::call(
        &scratch,
        &root,
        start("resume"),
        deadline(),
        |_, _| Ok(()),
        |_, _, _, _| panic!("no writer"),
    );
    assert!(matches!(result, Ok(Ok(LifecycleReply::Miss))));
    assert!(!consumers::has_store(&scratch).unwrap());
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    Writers::open(&scratch).unwrap().close().unwrap();
}
