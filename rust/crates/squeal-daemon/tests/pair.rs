#![cfg(feature = "daemon-allocator")]

use std::process::Command;

#[test]
fn private_entry_never_prints_even_on_bad_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_squeal-dev"))
        .env_clear()
        .arg("private-pair")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

use squeal_daemon::{scratch::Scratch, socket::pair::Pair};
use squeal_store::StoreKind;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const DEV: &str = env!("CARGO_BIN_EXE_squeal-dev");
const TOKEN: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";
fn fixture() -> (tempfile::TempDir, PathBuf, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, root, scratch)
}

#[test]
fn one_private_refusal_without_listener_or_writes() {
    let (_tmp, root, scratch) = fixture();
    let by = Instant::now() + Duration::from_secs(2);
    let (pair, body) = Pair::start(
        Path::new(DEV),
        &scratch,
        &root,
        TOKEN,
        b"\x00\x00\x00\x02\x0c?",
        by,
    )
    .unwrap();
    assert_eq!(body, format!(r#"[1,"{TOKEN}",false,1]"#).as_bytes());
    pair.finish().unwrap();
    assert!(!scratch.socket().unwrap().exists());
    for kind in StoreKind::ALL {
        assert_eq!(scratch.database(kind).unwrap().metadata().unwrap().len(), 0);
    }
}
