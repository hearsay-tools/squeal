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
