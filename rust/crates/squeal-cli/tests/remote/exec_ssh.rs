use super::*;
use std::{fs, io::Write};

fn target() -> ExecSshTarget {
    ExecSshTarget {
        destination: "dev@box".into(),
        args: vec!["-o".into(), "ControlPath=/tmp/shared".into()],
        ssh: None,
    }
}

#[test]
fn remote_argv_quotes_the_tree_path_and_command_and_never_uses_a_tty_for_kill() {
    let target = target();
    let args = ["printf".into(), "%s".into(), "a $b'c".into()];
    let mut c = RemoteCommand {
        ssh: &target,
        tree_root: "/a b",
        env_path: "/node x",
        token: "abc",
        command: &args,
        tty: Some(false),
    };
    assert_eq!(pid_file(c.token), "../tmp/squeal-exec-ba7816bf8f01cfea.pid");
    assert_eq!(
        remote_script(&c),
        "cd '/a b' || exit 126\nmkdir -p ../tmp && echo $$ > ../tmp/squeal-exec-ba7816bf8f01cfea.pid\nPATH='/node x':\"$PATH\"; export PATH\ntrap : INT TERM HUP\nprintf %s 'a $b'\\''c'"
    );
    assert_eq!(remote_args(&c)[0], "-T");
    c.tty = Some(true);
    assert_eq!(remote_args(&c)[0], "-t");
    assert_eq!(
        kill_args(&c, "SIGTERM"),
        [
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "ControlPath=/tmp/shared",
            "dev@box",
            "cd '/a b' && kill -s TERM -- \"-$(cat ../tmp/squeal-exec-ba7816bf8f01cfea.pid)\""
        ]
    );
}

// Run the signal receiver in a private child, never in the concurrent test runner.
#[test]
fn forward_over_control_path_or_signal_the_local_ssh() {
    if let Some(program) = std::env::var_os("TEST_EXEC_SSH_CHILD") {
        let mut ssh = target();
        ssh.ssh = Some(program.to_str().unwrap().into());
        let args = ["true".into()];
        let c = RemoteCommand {
            ssh: &ssh,
            tree_root: "/tree",
            env_path: "/bin",
            token: "abc",
            command: &args,
            tty: None,
        };
        let mut spawned = false;
        let status = run_remote(&c, |_| spawned = true).unwrap();
        assert!(spawned);
        assert_eq!(status, 143);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("fake-ssh");
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(&script)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    writer
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"#!/bin/sh
[ "$1" = -T ] && [ "$3" = BatchMode=yes ] && [ "$5" = ControlPath=/tmp/shared ] || exit 10
case "$7" in
 *'kill -s TERM'*) echo sent >> log; [ "$MODE" = remote ] || exit 255; touch sent; exit 0;;
esac
trap 'echo local >> log; exit 143' TERM
kill -TERM "$PPID"
i=0
while [ "$i" -lt 200 ]; do
  if [ -e sent ]; then exit 143; fi
  sleep 0.02
  i=$((i+1))
done
exit 1
"#,
        )
        .unwrap();
    assert!(writer.wait().unwrap().success());
    for (mode, log) in [("fallback", "sent\nlocal\n"), ("remote", "sent\n")] {
        fs::write(dir.path().join("log"), "").unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .current_dir(dir.path())
            .env_clear()
            .env("HOME", dir.path())
            .env("TMPDIR", dir.path())
            .env("PATH", "/usr/bin:/bin")
            .env("TEST_EXEC_SSH_CHILD", &script)
            .env("MODE", mode)
            .args([
                "--exact",
                "exec_ssh::tests::forward_over_control_path_or_signal_the_local_ssh",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert_eq!(fs::read_to_string(dir.path().join("log")).unwrap(), log);
    }
}

#[test]
fn remote_shell_preserves_argv_path_pid_and_exit_code_and_missing_ssh_is_not_run() {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("work's tree");
    fs::create_dir(&tree).unwrap();
    let mut ssh = target();
    ssh.ssh = Some(tree.join("missing").display().to_string());
    let args = [
        "/bin/sh".into(),
        "-c".into(),
        "printf '%s' \"$PATH\"; exit 42".into(),
    ];
    let c = RemoteCommand {
        ssh: &ssh,
        tree_root: tree.to_str().unwrap(),
        env_path: "/node path",
        token: "token",
        command: &args,
        tty: None,
    };
    let output = Command::new("/bin/sh")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .arg("-c")
        .arg(remote_args(&c).last().unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(42));
    assert_eq!(output.stdout, b"/node path:/usr/bin:/bin");
    assert!(
        fs::read_to_string(tree.join(pid_file("token")))
            .unwrap()
            .trim()
            .parse::<u32>()
            .is_ok()
    );
    let e = run_remote(&c, |_| panic!("no child")).unwrap_err();
    assert_eq!(e.code, 127);
    let program = ssh.ssh.as_ref().unwrap();
    assert_eq!(
        e.failed,
        format!("could not run {program}: spawn {program} ENOENT")
    );
    fs::write(program, "not executable").unwrap();
    let e = run_remote(&c, |_| panic!("no child")).unwrap_err();
    assert_eq!(e.code, 126);
    assert_eq!(
        e.failed,
        format!("could not run {program}: spawn {program} EACCES")
    );
}
