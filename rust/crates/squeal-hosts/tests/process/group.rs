use super::shell;
use rustix::process::{Pid, Signal, test_kill_process};
use squeal_hosts::process::group::start_group;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};
use tempfile::tempdir;

pub(super) fn wait_for(mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "condition did not hold"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(super) fn read_pid(root: &Path) -> Pid {
    let read = || {
        fs::read_to_string(root.join("pid"))
            .ok()?
            .trim()
            .parse()
            .ok()
            .and_then(Pid::from_raw)
    };
    wait_for(|| read().is_some());
    read().unwrap()
}

pub(super) fn assert_gone(pid: Pid) {
    wait_for(|| test_kill_process(pid) == Err(rustix::io::Errno::SRCH));
}

#[test]
fn group_appends_both_logs_and_reports_exit() {
    let dir = tempdir().unwrap();
    let opts = shell(dir.path(), "printf '%s' \"$PWD\"; echo bad >&2; exit 7");
    fs::write(&opts.stdout, "old:").unwrap();
    fs::write(&opts.stderr, "previous\n").unwrap();
    let exit = start_group(&opts).wait();
    assert_eq!(exit.code, Some(7), "{exit:?}");
    assert_eq!(exit.signal, None);
    assert_eq!(exit.error, None);
    assert_eq!(
        fs::read_to_string(opts.stdout).unwrap(),
        format!("old:{}", dir.path().display())
    );
    assert_eq!(fs::read_to_string(opts.stderr).unwrap(), "previous\nbad\n");
}

#[test]
fn signalling_during_and_after_a_clean_exit_is_harmless() {
    let dir = tempdir().unwrap();
    let mut group = start_group(&shell(dir.path(), "exit 0"));
    wait_for(|| {
        group.kill(Signal::CONT).unwrap();
        group.try_wait().is_some()
    });
    group.kill(Signal::TERM).unwrap();
    let exit = group.wait();
    assert_eq!(exit.error, None);
    assert_eq!(exit.code, Some(0));
}

#[test]
fn missing_program_is_not_a_test_failure() {
    let dir = tempdir().unwrap();
    let mut opts = shell(dir.path(), "");
    opts.command = "absent".into();
    let exit = start_group(&opts).wait();
    assert_eq!((exit.code, exit.signal), (None, None));
    assert!(exit.error.unwrap().contains("absent"));
}

#[test]
fn reaps_survivors_even_before_caller_waits() {
    let dir = tempdir().unwrap();
    let proc = start_group(&shell(dir.path(), "/bin/sleep 30 & echo $! > pid; exit 0"));
    assert_gone(read_pid(dir.path()));
    let exit = proc.wait();
    assert_eq!(exit.error, None);
    assert_eq!(exit.code, Some(0));
}

#[test]
fn drop_stops_group_and_reaps_leader() {
    let dir = tempdir().unwrap();
    let proc = start_group(&shell(dir.path(), "/bin/sleep 30 & echo $! > pid; wait"));
    let child = read_pid(dir.path());
    assert!(test_kill_process(child).is_ok());
    drop(proc);
    assert_gone(child);
}

#[cfg(target_os = "linux")]
#[test]
fn idle_io_uses_only_registered_path_and_falls_back_when_refused() {
    let dir = tempdir().unwrap();
    let bin = dir.path().join("ionice");
    let mut opts = shell(dir.path(), "echo ran");
    opts.idle_io = true;
    for script in ["exit 1", "echo \"$1 $2 $3\"; shift 3; exec \"$@\""] {
        // A child writes the script: a file this process holds open for writing
        // can be inherited by a parallel test's fork, and then cannot be run.
        let write = std::process::Command::new("/bin/sh")
            .args([
                "-c",
                r##"printf '#!/bin/sh\n%s\n' "$2" > "$1" && chmod 700 "$1""##,
                "write",
            ])
            .arg(&bin)
            .arg(script)
            .status();
        assert!(write.unwrap().success());
        assert_eq!(start_group(&opts).wait().code, Some(0));
    }
    assert_eq!(
        fs::read_to_string(opts.stdout).unwrap(),
        "ran\n-c 3 --\nran\n"
    );
}

#[test]
fn nice_lowers_only_the_child() {
    use rustix::process::getpriority_process;
    let dir = tempdir().unwrap();
    let before = getpriority_process(None).unwrap();
    let mut opts = shell(dir.path(), "echo $$ > pid; exec /bin/sleep 30");
    opts.nice = 19;
    let proc = start_group(&opts);
    let leader = read_pid(dir.path());
    assert_eq!(getpriority_process(Some(leader)).unwrap(), 19);
    assert_eq!(getpriority_process(None).unwrap(), before);
    drop(proc);
    assert_gone(leader);
}

/// 032-891. When the memory runs out, the kernel ends a run and not us.
#[cfg(target_os = "linux")]
#[test]
fn the_kernel_ends_a_child_and_what_it_starts_first() {
    let of = |p: &str| -> i32 {
        let text = fs::read_to_string(format!("/proc/{p}/oom_score_adj"));
        text.unwrap().trim().parse().unwrap()
    };
    let before = of("self");
    // The shell waits: what it starts after its own start inherits the value.
    let script = "while [ ! -e go ];do /bin/sleep 0.01;done;/bin/sleep 30 & echo $! > pid;wait";
    for logs in [true, false] {
        let dir = tempdir().unwrap();
        let group = if logs {
            start_group(&shell(dir.path(), script))
        } else {
            let mut sh = std::process::Command::new("/bin/sh");
            squeal_hosts::process::group::spawn_stdio(
                sh.args(["-c", script]).current_dir(dir.path()),
            )
            .unwrap()
        };
        fs::write(dir.path().join("go"), "").unwrap();
        let child = read_pid(dir.path()).to_string();
        assert_eq!(of(&child), (before.max(0) + 500).min(1000), "{logs}");
        assert_eq!(of("self"), before);
        drop(group);
    }
}

// Exercise the private signal paths without exposing a fake kernel in the host API.
#[path = "../../src/process/pgrp.rs"]
mod pgrp;

fn with_zombie(check: impl FnOnce(Pid)) {
    use rustix::process::WaitIdOptions;
    use std::os::unix::process::CommandExt;
    let mut child = std::process::Command::new("/usr/bin/true")
        .process_group(0)
        .spawn()
        .unwrap();
    let pid = Pid::from_child(&child);
    assert_eq!(pgrp::exited(pid, WaitIdOptions::empty()), Ok(true));
    check(pid);
    assert!(child.wait().unwrap().success());
}

#[test]
fn caller_permission_denied_needs_positive_membership_evidence() {
    use pgrp::GroupMembership::*;
    use rustix::io::Errno;
    with_zombie(|pid| {
        for membership in [EmptyOrOnlyLeader, HasOtherMember, Unknown] {
            let result = pgrp::caller(pid, Err(Errno::PERM), |_| membership);
            let expected = if membership == EmptyOrOnlyLeader {
                Ok(())
            } else {
                Err(Errno::PERM)
            };
            assert_eq!(result, expected, "{membership:?}");
        }
    });
}

#[test]
fn a_signal_refused_just_before_the_exit_is_told_is_harmless() {
    use std::os::unix::process::CommandExt;
    let mut child = std::process::Command::new("/bin/sleep")
        .arg("0.05")
        .process_group(0)
        .spawn()
        .unwrap();
    let refused = Err(rustix::io::Errno::PERM);
    let only = |_| pgrp::GroupMembership::EmptyOrOnlyLeader;
    assert_eq!(pgrp::caller(Pid::from_child(&child), refused, only), Ok(()));
    assert!(child.wait().unwrap().success());
}

#[test]
fn waiter_permission_denied_needs_positive_membership_evidence() {
    use pgrp::GroupMembership::*;
    use rustix::io::Errno;
    with_zombie(|pid| {
        for membership in [EmptyOrOnlyLeader, HasOtherMember, Unknown] {
            let mut errors = vec![];
            pgrp::cleanup(pid, Ok(true), Err(Errno::PERM), |_| membership, &mut errors);
            assert_eq!(
                errors.is_empty(),
                membership == EmptyOrOnlyLeader,
                "{membership:?}"
            );
            if let Some(error) = errors.first() {
                assert_eq!(
                    *error,
                    format!("killpg {pid} during cleanup: {}", Errno::PERM)
                );
            }
        }
    });
}

#[test]
fn membership_retries_full_buffers_and_rejects_incomplete_answers() {
    use pgrp::GroupMembership::*;
    with_zombie(|pid| {
        let expected = if cfg!(target_os = "macos") {
            EmptyOrOnlyLeader
        } else {
            Unknown
        };
        assert_eq!(pgrp::membership(pid), expected);
        assert_eq!(pgrp::members(pid, |_, _| None), Unknown);
        assert_eq!(pgrp::members(pid, |_, _| Some(1)), Unknown);
        assert_eq!(pgrp::members(pid, |_, _| Some(0)), EmptyOrOnlyLeader);
        let mut first = None;
        let answer = pgrp::members(pid, |leader, pids| {
            if let Some(size) = first {
                assert!(pids.len() > size);
                pids[0] = 1;
                return Some(size_of::<i32>());
            }
            first = Some(pids.len());
            pids.fill(leader.as_raw_nonzero().get());
            Some(std::mem::size_of_val(pids))
        });
        assert_eq!(answer, HasOtherMember);
    });
}

#[test]
fn independent_permission_refused_for_a_living_child_stays_an_error() {
    use std::os::unix::process::CommandExt;
    use rustix::io::Errno;
    let mut child = std::process::Command::new("/bin/sleep").arg("5").process_group(0).spawn().unwrap();
    let pid = Pid::from_child(&child);
    let result = pgrp::caller(pid, Err(Errno::PERM), |_| pgrp::GroupMembership::EmptyOrOnlyLeader);
    let alive = child.try_wait().unwrap().is_none();
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(result, Err(Errno::PERM));
    assert!(alive, "negative control exited while checking refusal");
}
