#[path = "ssh/commands.rs"]
mod commands;
#[path = "ssh/disk.rs"]
mod disk;
#[path = "ssh/git.rs"]
mod git;
#[path = "ssh/process.rs"]
mod process;
#[path = "ssh/recheck.rs"]
mod recheck;

use squeal_remote::{provider::SshTarget, ssh::*};
use squeal_worktree::WorktreeEnv;
use std::path::Path;
use std::{fs, io::Write, path::PathBuf};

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
            "-o",
            "ServerAliveInterval=10",
            "-o",
            "ServerAliveCountMax=2",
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
    // Write the script in a child so no concurrent test fork in this process
    // can inherit a writable descriptor and trigger Linux ETXTBSY on exec.
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "--"])
        .arg(&path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "#!/bin/sh\n{body}").unwrap();
    assert!(child.wait().unwrap().success());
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

#[test]
fn long_temp_alias_shortens_to_the_same_directory_and_leaves_listener_room() {
    use std::os::unix::{fs::symlink, net::UnixListener};
    let short = tempfile::tempdir_in("/tmp").unwrap();
    let long = short.path().join("alias".repeat(20));
    symlink(short.path(), &long).unwrap();
    let root = Path::new("/repo");
    let socket = control_socket(&target(), "m", root, &long).unwrap();
    assert_eq!(
        socket.parent().unwrap(),
        short.path().canonicalize().unwrap()
    );
    let _listener = UnixListener::bind(format!("{}.0123456789abcdef", socket.display())).unwrap();
    assert!(control_socket(&target(), "m", root, Path::new("relative")).is_none());
}
