//! 032-786: a tool that stays on the stable leaves daemons that wait for the
//! lock of the worktree which the native daemon serves.
use super::*;

#[test]
fn a_rollback_waits_for_the_stable_daemons_that_wait_for_the_lock() {
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let r = Repo::new(home, "repo");
    let launcher = home.join("bin/squeal");
    let ts = "#!/bin/sh\n# squeal-launcher format 10\necho old\n";
    fs::write(&launcher, ts).unwrap();
    pack(home, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(r.cmd(BIN).args(["update", "--yes"]).args(channel::opt_in()));
    ok(r.cmd(&launcher).arg("start"));
    r.pass(&mut r.cmd(&launcher));
    let mut waiting = [(), ()].map(|()| {
        r.ts()
            .arg("daemon")
            .arg(&r.root)
            .args(["--await-lock", "6000"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    });
    std::thread::sleep(Duration::from_millis(1500));
    for daemon in &mut waiting {
        assert!(daemon.try_wait().unwrap().is_none(), "it waits");
    }
    let report = ok(r.cmd(BIN).args(["update", "--rollback", "--yes"]));
    let line = "Waiting up to 45 s for 2 waiting daemon(s) of the stable Squeal to end\n";
    assert_eq!(report.matches(line).count(), 1, "{report}");
    for daemon in &mut waiting {
        assert!(daemon.wait().unwrap().success());
    }
    assert_eq!(fs::read_to_string(&launcher).unwrap(), ts);
    let left = ok(r.cmd(BIN).args(["update", "--check"]));
    assert!(!left.contains("PID"), "{left}");
}

#[test]
fn rollback_claims_launch_before_shutdown_and_waits_for_a_killed_holder() {
    use std::io::{BufRead, BufReader};
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let r = Repo::new(home, "repo");
    let launcher = home.join("bin/squeal");
    let ts = "#!/bin/sh\n# squeal-launcher format 10\necho old\n";
    fs::write(&launcher, ts).unwrap();
    pack(home, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(r.cmd(BIN).args(["update", "--yes"]).args(channel::opt_in()));
    ok(r.cmd(&launcher).arg("start"));
    r.pass(&mut r.cmd(&launcher));
    let check = || ok(r.cmd(BIN).args(["update", "--check"]));
    let before = check();
    assert!(before.contains("native clone daemon PID"));
    let mut holder = r
        .cmd("python3")
        .args([
            "-c",
            r#"
import fcntl, sys
f = open('.git/squeal/daemon-launch.lock')
fcntl.flock(f, fcntl.LOCK_EX)
print('ready', flush=True)
sys.stdin.read()
"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let ready = BufReader::new(holder.stdout.take().unwrap());
    assert_eq!(ready.lines().next().unwrap().unwrap(), "ready");
    let mut rollback = r
        .cmd(BIN)
        .args(["update", "--rollback", "--yes"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(rollback.stdout.take().unwrap());
    let mut lines = lines.lines().map(Result::unwrap);
    assert!(lines.any(|line| line.contains("Waiting up to 20 s")));
    assert_eq!(check(), before, "no stop before the claim");
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert!(rollback.wait().unwrap().success());
    assert_eq!(fs::read_to_string(&launcher).unwrap(), ts);
}
