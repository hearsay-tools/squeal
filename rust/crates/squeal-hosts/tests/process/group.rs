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
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let bin = dir.path().join("ionice");
    let mut opts = shell(dir.path(), "echo ran");
    opts.idle_io = true;
    for script in ["exit 1", "echo \"$1 $2 $3\"; shift 3; exec \"$@\""] {
        fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o700)).unwrap();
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
