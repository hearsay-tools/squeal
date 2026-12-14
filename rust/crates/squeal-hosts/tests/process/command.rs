use super::worktree;
use squeal_hosts::process::command::{GenericProcessHost, HostOutcome, ProcessCommand};
use squeal_hosts::process::pool::ProcessPoolOptions;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;

fn command(root: &Path, script: &str) -> ProcessCommand {
    ProcessCommand::new("sh", ["-c", script], root.join("out"), root.join("err"))
}

#[test]
fn runs_by_worktree_path_without_node_or_daemon_variables() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    symlink("/bin/sh", root.join("sh")).unwrap();
    let env = worktree(root);
    let mut probe = env.command(Path::new("/bin/sh")).unwrap();
    let lookup = probe.args(["-c", "command -v node"]).output().unwrap();
    assert!(!lookup.status.success() && lookup.stdout.is_empty());
    let host = GenericProcessHost::new(&env);
    let cmd = command(
        root,
        r#"
        if command -v node || [ -n "$CARGO_PKG_NAME" ]; then exit 6; fi
        [ "$PWD" = "$HOME" ] && [ "$PATH" = "$PWD" ] && [ "$TMPDIR" = "$PWD/scratch" ] || exit 7
        echo ok; echo detail >&2
    "#,
    );
    let result = host.run(&cmd, &Default::default());
    assert_eq!(result.identity.node_version, "native");
    assert_eq!(result.outcome, HostOutcome::Pass);
    assert_eq!(result.exit.unwrap().code, Some(0));
    assert_eq!(fs::read_to_string(result.stdout).unwrap(), "ok\n");
    assert_eq!(fs::read_to_string(result.stderr).unwrap(), "detail\n");
}

#[test]
fn failure_uses_only_new_logs_and_node_26_vt_rules() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    symlink("/bin/sh", root.join("sh")).unwrap();
    let env = worktree(root);
    let host = GenericProcessHost::new(&env);
    fs::write(root.join("err"), "previous failure\n").unwrap();
    let cmd = command(
        root,
        "echo noise; printf 'A\\033[38:2:1:2:3mB🎉\\n' >&2; exit 9",
    );
    let report = host.run(&cmd, &Default::default());
    assert_eq!(report.exit.unwrap().code, Some(9));
    let HostOutcome::Fail(failure) = report.outcome else {
        panic!("expected failed command")
    };
    assert_eq!(failure.described.summary, "AB🎉");
    assert_eq!(failure.described.fingerprint, "ProcessError: AB🎉 @ ?");
    assert_eq!(
        failure.errors[0]["message"].as_str(),
        Some("A\x1b[38:2:1:2:3mB🎉\n")
    );

    let message = format!("{}🎉tail", "a".repeat(296));
    let cmd = command(root, &format!("echo '{message}'; exit 2"));
    let HostOutcome::Fail(failure) = host.run(&cmd, &Default::default()).outcome else {
        panic!()
    };
    let summary = squeal_json::to_string(&failure.described.summary.into());
    assert!(summary.ends_with(r#"\ud83c...""#), "{summary}");
}

#[test]
fn spawn_signal_and_stopped_commands_are_errors_not_failures_or_passes() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let env = worktree(root);
    let host = GenericProcessHost::new(&env);
    let cmd = command(root, "kill -TERM $$");
    let missing = host.run(&cmd, &Default::default());
    assert!(matches!(missing.outcome, HostOutcome::Error(_)));
    assert!(missing.exit.unwrap().error.is_some());
    symlink("/bin/sh", root.join("sh")).unwrap();
    let signal = host.run(&cmd, &Default::default());
    assert!(matches!(signal.outcome, HostOutcome::Error(_)));
    assert!(signal.exit.unwrap().signal.is_some());
    let cancelled = host.run(
        &cmd,
        &ProcessPoolOptions {
            cancel: Some(&AtomicBool::new(true)),
            ..Default::default()
        },
    );
    assert!(matches!(cancelled.outcome, HostOutcome::Error(_)));
    assert!(cancelled.cancelled && cancelled.exit.is_none());
    let cmd = command(root, "trap 'exit 0' TERM; /bin/sleep 30 & wait");
    let timed_out = host.run(
        &cmd,
        &ProcessPoolOptions {
            timeout_ms: Some(200),
            ..Default::default()
        },
    );
    assert!(timed_out.expired);
    assert!(matches!(timed_out.outcome, HostOutcome::Error(_)));
    assert_eq!(timed_out.exit.unwrap().code, Some(0));
}

#[test]
fn cleanup_cannot_substitute_another_runs_diagnostic() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let env = worktree(root);
    let host = GenericProcessHost::new(&env);
    let mut cmd = command(root, "echo original >&2; exit 1");
    cmd.command = "/bin/sh".into();
    let result = host.run(
        &cmd,
        &ProcessPoolOptions {
            cleanup: Some(&|unit| {
                fs::rename(&unit.stderr, root.join("previous")).unwrap();
                fs::write(&unit.stderr, "next run").unwrap();
            }),
            ..Default::default()
        },
    );
    let HostOutcome::Fail(failure) = result.outcome else {
        panic!()
    };
    assert_eq!(failure.described.summary, "original");
}
