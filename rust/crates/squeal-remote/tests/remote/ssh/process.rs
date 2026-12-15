use super::*;
use rustix::process::{Pid, Signal, getpgid, getpgrp, kill_process, test_kill_process};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

#[test]
fn close_only_through_present_socket_with_target_environment() {
    let mut l = login("echo \"$*|$LOCAL|$REMOTE\" >> calls");
    l.target.env = Some([("REMOTE".into(), "there".into())].into());
    let socket = l.root.path().join("socket");
    let calls = l.root.path().join("calls");
    close_master(&l.env, &l.target, &socket, 3000);
    assert!(!calls.exists());
    fs::write(&socket, "").unwrap();
    close_master(&l.env, &l.target, &socket, 3000);
    assert_eq!(
        fs::read_to_string(calls).unwrap(),
        format!(
            "-p 2222 -o ControlPath={} -O exit box||there\n",
            socket.display()
        )
    );
}

#[test]
fn duplex_pipes_and_failure_classification() {
    let mut l = login("echo \"$LOCAL:$6:$7\"; cat; echo note >&2; echo '  last  ' >&2; exit 255");
    l.target.ssh = None; // Locate the stub through the explicit PATH.
    let input = vec![b'x'; 200_000];
    let result = ssh_run(
        &l.env,
        &l.target,
        "echo hi",
        RunOptions {
            input: &input,
            ..RunOptions::new(5000)
        },
    );
    assert_eq!(result.code, Some(255));
    assert_eq!(
        result.stdout,
        format!("yes:box:echo hi\n{}", "x".repeat(input.len()))
    );
    assert_eq!(ssh_failure("look", &result), "look:   last");
    assert_eq!(
        ssh_failure("look", &SshResult::default()),
        "look: exit code null"
    );
}

#[test]
fn spawn_failure_names_the_selected_program_and_os_cause() {
    let mut l = login("exit 1");
    let absent = l.root.path().join("absent");
    l.target.env = Some([("PATH".into(), absent.into())].into());
    let override_path = l.root.path().join("not-ssh");
    for (ssh, expected) in [
        (None, Path::new("ssh")),
        (Some(override_path.clone()), override_path.as_path()),
    ] {
        l.target.ssh = ssh;
        let failed = ssh_run(&l.env, &l.target, "true", RunOptions::new(500));
        let cause = std::io::Error::from_raw_os_error(rustix::io::Errno::NOENT.raw_os_error());
        assert_eq!(
            ssh_failure("look", &failed),
            format!(
                "look: could not start ssh: spawn {} {cause}",
                expected.display()
            )
        );
    }
}

#[test]
fn stderr_keeps_last_4000_utf16_units_and_early_stdin_close_is_ok() {
    let l = login("exec 0<&-; printf '%05000d🙂' 0 >&2");
    let r = ssh_run(
        &l.env,
        &l.target,
        "true",
        RunOptions {
            input: &vec![1; 300_000],
            ..RunOptions::new(5000)
        },
    );
    assert_eq!(r.code, Some(0));
    assert_eq!(r.stderr, format!("{}🙂", "0".repeat(3998)).as_str());
}

#[test]
fn abort_before_or_during_a_command_reaps_the_child() {
    let l = login("trap '' TERM; echo $$ > pid; exec sleep 30");
    let cancelled = AtomicBool::new(true);
    let run = || {
        ssh_run(
            &l.env,
            &l.target,
            "true",
            RunOptions {
                cancelled: Some(&cancelled),
                ..RunOptions::new(60_000)
            },
        )
    };
    assert_eq!(run().failure.as_deref(), Some("aborted before it started"));
    let pid = l.root.path().join("pid");
    assert!(!pid.exists());
    cancelled.store(false, Ordering::Release);
    let started = Instant::now();
    thread::scope(|s| {
        s.spawn(|| {
            while !pid.exists() && started.elapsed() < Duration::from_secs(3) {
                thread::sleep(Duration::from_millis(5));
            }
            cancelled.store(true, Ordering::Release);
        });
        let result = run();
        assert_eq!(result.failure.as_deref(), Some("aborted"));
        assert_eq!(result.code, None);
    });
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(test_kill_process(read_pid(&pid)).is_err());
}

fn read_pid(file: &Path) -> Pid {
    Pid::from_raw(fs::read_to_string(file).unwrap().trim().parse().unwrap()).unwrap()
}

struct Holder(Pid);
impl Drop for Holder {
    fn drop(&mut self) {
        let _ = kill_process(self.0, Signal::KILL);
    }
}

#[test]
fn ssh_leads_a_private_group_and_can_leave_its_master() {
    let l = login("sleep 15 </dev/null >/dev/null 2>&1 & echo $! > holder; read done");
    let mut child = spawn_ssh(&l.env, &l.target, "true").unwrap();
    let leader = Pid::from_raw(child.id() as i32).unwrap();
    assert_eq!(getpgid(Some(leader)).unwrap(), leader);
    assert_ne!(leader, getpgrp());
    writeln!(child.stdin.take().unwrap(), "done").unwrap();
    assert!(
        child
            .wait_timeout(Duration::from_secs(3))
            .unwrap()
            .unwrap()
            .success()
    );
    let holder = Holder(read_pid(&l.root.path().join("holder")));
    assert_eq!(getpgid(Some(holder.0)).unwrap(), leader);
}

#[test]
fn deadline_does_not_wait_for_or_kill_the_shared_master_holding_output() {
    let l = login("sleep 15 & echo $! > holder; echo $$ > pid; echo partial; wait");
    let start = Instant::now();
    let result = ssh_run(&l.env, &l.target, "true", RunOptions::new(300));
    assert!(l.root.path().join("holder").exists(), "{result:?}");
    let holder = Holder(read_pid(&l.root.path().join("holder")));
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_eq!(result.code, None);
    assert_eq!(result.stdout, "partial\n");
    assert_eq!(result.failure.as_deref(), Some("no answer within 300 ms"));
    assert!(test_kill_process(read_pid(&l.root.path().join("pid"))).is_err());
    assert!(test_kill_process(holder.0).is_ok());
}

#[test]
fn closing_a_stuck_master_is_bounded_and_reaps_the_exit_client() {
    let l = login("trap '' TERM; echo $$ > pid; exec sleep 15");
    let socket = l.root.path().join("socket");
    fs::write(&socket, "").unwrap();
    let start = Instant::now();
    close_master(&l.env, &l.target, &socket, 300);
    assert!(start.elapsed() < Duration::from_secs(3));
    assert!(test_kill_process(read_pid(&l.root.path().join("pid"))).is_err());
}

#[test]
fn override_supplies_the_search_path_and_replaces_the_worktree_environment() {
    let mut l = login("exit 1");
    let dir = l.root.path().join("remote");
    fs::create_dir(&dir).unwrap();
    executable(&dir, "ssh", "printf '%s' \"$LOCAL:$REMOTE\"");
    l.target.ssh = None;
    l.target.env = Some(
        [
            ("PATH".into(), dir.into()),
            ("REMOTE".into(), "there".into()),
        ]
        .into(),
    );
    let result = ssh_run(&l.env, &l.target, "true", RunOptions::new(3000));
    assert_eq!(result.stdout, ":there");
    l.target.destination = "-invalid".into();
    let failed = ssh_run(&l.env, &l.target, "true", RunOptions::new(3000));
    assert_eq!(failed.code, None);
    assert!(failed.failure.unwrap().contains("invalid ssh destination"));
}
