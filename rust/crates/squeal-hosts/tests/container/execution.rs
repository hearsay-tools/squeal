use super::fixture::Fixture;
use squeal_hosts::{
    container::{Batch, State},
    process::command::HostOutcome,
};
use std::{
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

fn batch(f: &Fixture) -> Batch {
    Batch::new(
        "tool",
        f.root().join("logs/out"),
        f.root().join("logs/err"),
        3000,
    )
}

#[test]
fn paths_env_and_provenance_go_through_the_real_cli() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    let mut b = batch(&f);
    b.command = f.root().join("bin/tool").to_str().unwrap().into();
    b.args = vec!["-v".into(), "two words".into(), "$(exit 1)".into()];
    b.files = vec![f.root().join("a b.py"), "tests/c.py".into()];
    b.slots.insert("SQUEAL_SLOT".into(), "4".into());
    let result = r.run_batch(&b, None).unwrap();
    assert_eq!(result.outcome, HostOutcome::Pass);
    assert_eq!(result.remote, "container backend");
    assert_eq!(result.key.core.node_version, "native");
    assert_eq!(
        f.read("logs/out"),
        "out:/app/bin/tool -v two words $(exit 1) a b.py tests/c.py\n"
    );
    assert_eq!(f.read("logs/err"), "diagnostic\n");
    let calls = f.read("calls");
    assert!(calls.lines().any(
        |l| l.contains("--workdir=/app --env=SQUEAL_SLOT=4 abcd sh -c ")
            && l.contains(" /app/bin/tool -v")
    ));
    assert!(!calls.contains("PRIVATE") && !calls.contains("not-passed"));
    b.slots.insert("NOT_ALLOWED".into(), "x".into());
    assert!(r.run_batch(&b, None).is_err());
    b.slots.clear();
    b.files = vec!["../outside".into()];
    assert!(r.run_batch(&b, None).is_err());
    assert_eq!(f.read("calls").matches(" /app/bin/tool -v").count(), 1);
}

#[test]
fn nonzero_exit_uses_only_this_runs_stderr_and_keeps_raw_logs() {
    let f = Fixture::new();
    f.allow(true);
    let mut b = batch(&f);
    b.args.push("fail".into());
    f.write("logs/err", "old failure\n");
    let result = f.runner().run_batch(&b, None).unwrap();
    assert_eq!(result.exit.unwrap().code, Some(4));
    assert!(
        f.read("logs/err")
            .starts_with("old failure\n\x1b[31mfailed here")
    );
    let HostOutcome::Fail(failure) = result.outcome else {
        panic!("expected command failure")
    };
    assert_eq!(failure.described.summary, "failed here");
    assert_eq!(failure.errors[0]["name"], "ProcessError");
    assert_eq!(
        result.failure.unwrap().as_str(),
        Some("failed here (in container backend)")
    );
}

#[test]
fn withdraw_and_rebuild_do_not_run_a_stale_batch() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    let b = batch(&f);
    r.preflight("tool").unwrap();
    f.write("rebuilt", "");
    assert_eq!(r.run_batch(&b, None).unwrap_err().state, State::Rekey);
    f.allow(false);
    assert_eq!(r.run_batch(&b, None).unwrap_err().state, State::Unconsented);
    assert!(!f.root().join("logs/out").exists());
    assert!(!f.root().join("live").exists());
}

#[test]
fn timeout_and_cancel_reap_the_cli_and_remove_the_daemon_side_exec() {
    for cancel in [false, true] {
        let f = Fixture::new();
        f.allow(true);
        let mut r = f.runner();
        let mut b = batch(&f);
        b.args.push("block".into());
        if !cancel {
            b.timeout_ms = 300;
        }
        // Independent of the Docker client's process group. Only the fake daemon's rm can stop it.
        let mut child = Command::new("/bin/sleep")
            .env_clear()
            .arg("10")
            .spawn()
            .unwrap();
        f.write("daemon-child", &format!("{}\n", child.id()));
        let flag = AtomicBool::new(false);
        let start = Instant::now();
        let result = thread::scope(|scope| {
            if cancel {
                scope.spawn(|| {
                    while !f.root().join("active").exists()
                        && start.elapsed() < Duration::from_secs(3)
                    {
                        thread::sleep(Duration::from_millis(5))
                    }
                    flag.store(true, Ordering::Release);
                });
            }
            r.run_batch(&b, Some(&flag)).unwrap()
        });
        assert_eq!((result.expired, result.cancelled), (!cancel, cancel));
        assert!(matches!(result.outcome, HostOutcome::Error(_)));
        assert!(result.cleanup_error.is_none());
        assert!(result.exit.unwrap().signal.is_some());
        assert!(!f.root().join("live").exists());
        assert!(f.read("calls").contains("rm --force -- abcd"));
        assert!(!child.wait().unwrap().success());
        assert!(start.elapsed() < Duration::from_secs(6));
    }
}

#[test]
fn cleanup_failure_is_reported_and_close_can_retry() {
    let f = Fixture::new();
    f.allow(true);
    f.write("refuse-rm", "");
    let mut b = batch(&f);
    b.args.push("block".into());
    b.timeout_ms = 300;
    let mut r = f.runner();
    let report = r.run_batch(&b, None).unwrap();
    assert!(report.expired && report.cleanup_error.unwrap().note.contains("busy"));
    assert!(
        r.preflight("tool").is_err(),
        "must not reuse a container whose exec might still be running"
    );
    std::fs::remove_file(f.root().join("refuse-rm")).unwrap();
    r.close().unwrap();
    assert!(!f.root().join("live").exists());
}

#[test]
fn a_refusal_cannot_erase_the_last_selected_environment() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    let b = batch(&f);
    r.preflight("tool").unwrap();
    f.allow(false);
    assert_eq!(r.run_batch(&b, None).unwrap_err().state, State::Unconsented);
    f.policy("demo", "other");
    f.allow(true);
    assert_eq!(r.run_batch(&b, None).unwrap_err().state, State::Rekey);
    assert!(!f.root().join("logs/out").exists());
    r.preflight("tool").unwrap();
    assert_eq!(r.run_batch(&b, None).unwrap().outcome, HostOutcome::Pass);
}

#[test]
fn docker_exec_without_a_payload_result_is_not_a_test_failure() {
    for arg in [
        "daemon-error",
        "transport-error",
        "cli-error",
        "missing-exec",
        "missing-command",
        "lost-exit",
        "no-result",
    ] {
        let f = Fixture::new();
        f.allow(true);
        let mut r = f.runner();
        let mut b = batch(&f);
        b.args.push(arg.into());
        let error = r.run_batch(&b, None).unwrap_err();
        assert_eq!(error.state, State::DockerUnreachable);
        assert!(error.note.contains("docker exec"));
        if arg == "daemon-error" {
            assert!(
                error
                    .note
                    .contains("Error response from daemon: container is not running")
            );
        }
        assert!(!f.root().join("live").exists());
    }
}

#[test]
fn a_command_that_vanished_after_preflight_does_not_fail_a_test() {
    let f = Fixture::new();
    f.allow(true);
    let mut b = batch(&f);
    b.args.push("vanished".into());
    let error = f.runner().run_batch(&b, None).unwrap_err();
    assert_eq!(error.state, State::CommandMissing);
    assert!(error.note.contains("gone"));
    // Resolution alone isn't enough: a plain file is not executable.
    f.write("gone", "exit 0");
    let error = f.runner().run_batch(&b, None).unwrap_err();
    assert_eq!(error.state, State::CommandMissing);
    assert!(error.note.contains("gone"));
}

#[test]
fn a_confirmed_payload_failure_can_have_the_same_exit_and_text_as_docker() {
    let f = Fixture::new();
    f.allow(true);
    let mut b = batch(&f);
    b.args.push("lookalike".into());
    let result = f.runner().run_batch(&b, None).unwrap();
    assert_eq!(result.exit.unwrap().code, Some(1));
    let HostOutcome::Fail(failure) = result.outcome else {
        panic!("expected a payload failure")
    };
    assert_eq!(
        failure.described.summary,
        "Error response from daemon: container is not running"
    );
    assert_eq!(
        std::fs::read_dir(f.root().join("cache")).unwrap().count(),
        0
    );
}

#[test]
fn payload_can_return_shell_launch_error_codes() {
    for code in [127, 126] {
        let f = Fixture::new();
        f.allow(true);
        f.write(
            "payload.sh",
            &format!("echo 'ran payload' >&2; exit {code}"),
        );
        let result = f.runner().run_batch(&batch(&f), None).unwrap();
        assert_eq!(result.exit.unwrap().code, Some(code));
        let HostOutcome::Fail(failure) = result.outcome else {
            panic!("expected a payload failure for exit {code}")
        };
        assert_eq!(failure.described.summary, "ran payload");
    }
}

fn replacement_script(f: &Fixture, contents: &str) -> Batch {
    use std::os::unix::fs::PermissionsExt;
    f.allow(true);
    f.write("gone", contents);
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(f.root().join("gone"), mode).unwrap();
    let mut b = batch(f);
    b.args.push("vanished".into());
    b
}

#[test]
fn an_executable_script_can_itself_exit_127() {
    let f = Fixture::new();
    let b = replacement_script(&f, "#!  /bin/sh -e\necho started > marker; exit 127");
    let result = f.runner().run_batch(&b, None).unwrap();
    assert_eq!(f.read("marker"), "started\n");
    assert_eq!(result.exit.unwrap().code, Some(127));
    assert!(matches!(result.outcome, HostOutcome::Fail(_)));
}

#[test]
fn a_missing_script_interpreter_is_not_a_payload_exit() {
    for shebang in [
        "#!/no-such-interpreter",
        "#!  /no-such-interpreter -x\r",
        "#!/usr/bin/env no-such-interpreter",
    ] {
        let f = Fixture::new();
        let b = replacement_script(&f, &format!("{shebang}\necho started > marker"));
        let result = f.runner().run_batch(&b, None);
        assert!(!f.root().join("marker").exists());
        assert_eq!(
            result.unwrap_err().state,
            State::CommandMissing,
            "{shebang}"
        );
    }
}
