use squeal_remote::{provider::SshTarget, ssh::*};
use std::path::Path;

fn target() -> SshTarget {
    SshTarget {
        destination: "box".into(),
        args: vec!["-p".into(), "2222".into()],
        ..Default::default()
    }
}

#[test]
fn posix_words_and_master_options_preserve_user_precedence() {
    assert_eq!(shell_quote(""), "''");
    assert_eq!(shell_quote("a'b $x"), "'a'\\''b $x'");
    assert_eq!(shell_quote("aZ9_./:=@%+,-"), "aZ9_./:=@%+,-");
    let t = multiplexed(&target(), Path::new("/tmp/s"), 599.1);
    assert_eq!(
        ssh_args(&t, "true"),
        [
            "-T",
            "-o",
            "BatchMode=yes",
            "-p",
            "2222",
            "-o",
            "ControlMaster=auto",
            "-o",
            "ControlPath=/tmp/s",
            "-o",
            "ControlPersist=600",
            "box",
            "true"
        ]
    );
    assert_eq!(
        multiplexed(&target(), Path::new("/tmp/s"), 0.5)
            .args
            .last()
            .unwrap(),
        "ControlPersist=1"
    );
}

#[test]
fn socket_scopes_machine_and_worktree_and_bounds_bytes() {
    let dir = Path::new("/tmp");
    let root = Path::new("/srv/work/app");
    let s = control_socket(&target(), "machine", root, dir).unwrap();
    assert_eq!(s, dir.join("squeal-ssh-c99489949e023c57"));
    assert_ne!(
        control_socket(&target(), "machine", Path::new("/other"), dir).unwrap(),
        s
    );
    let custom = SshTarget {
        ssh: Some("/fake/ssh".into()),
        ..target()
    };
    assert!(control_socket(&custom, "machine", root, dir).is_none());
    assert!(control_socket(&target(), "machine", root, &dir.join("é".repeat(45))).is_none());
}

#[path = "ssh/process.rs"]
mod process;

use squeal_worktree::WorktreeEnv;
use std::{fs, io::Write, os::unix::fs::PermissionsExt, path::PathBuf};

// A concurrent fork could inherit another fixture’s writable descriptor until exec.
static SCRIPTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
struct Login {
    _scripts: std::sync::MutexGuard<'static, ()>,
    root: tempfile::TempDir,
    env: WorktreeEnv,
    target: SshTarget,
}

fn executable(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    let mut tmp = tempfile::NamedTempFile::new_in(dir).unwrap();
    writeln!(tmp, "#!/bin/sh\n{body}").unwrap();
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o755))
        .unwrap();
    tmp.as_file().sync_all().unwrap();
    tmp.into_temp_path().persist(&path).unwrap();
    path
}

fn login(body: &str) -> Login {
    let guard = SCRIPTS.lock().unwrap_or_else(|e| e.into_inner());
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let ssh = executable(path, "ssh", body);
    let vars = [
        (
            "PATH".into(),
            std::env::join_paths([path, Path::new("/bin"), Path::new("/usr/bin")]).unwrap(),
        ),
        ("LOCAL".into(), "yes".into()),
    ]
    .into();
    let env = WorktreeEnv::new(
        path.into(),
        path.into(),
        path.into(),
        path.join("git"),
        None,
        vars,
    )
    .unwrap();
    Login {
        _scripts: guard,
        root,
        env,
        target: SshTarget {
            ssh: Some(ssh),
            ..target()
        },
    }
}

#[path = "ssh/git.rs"]
mod git;

#[path = "ssh/commands.rs"]
mod commands;

fn places() -> squeal_remote::provider::RemotePlaces {
    let node = std::process::Command::new("node")
        .args(["-p", "process.execPath"])
        .output()
        .unwrap();
    assert!(node.status.success());
    squeal_remote::provider::RemotePlaces {
        node: String::from_utf8(node.stdout).unwrap().trim().into(),
        cache: ".test remote's cache".into(),
        tree: None,
    }
}

#[path = "ssh/disk.rs"]
mod disk;

#[path = "ssh/recheck.rs"]
mod recheck;
