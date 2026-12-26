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

#[test]
fn a_hook_waiting_at_cutover_cannot_revive_the_deselected_daemon() {
    use std::os::unix::fs::symlink;
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let r = Repo::new(home, "repo");
    pack(home, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(r.cmd(BIN).args(["update", "--yes"]).args(channel::opt_in()));
    let current = home.join("native/current");
    let selected = current.read_link().unwrap();
    let old = current.join("bin/squeal").canonicalize().unwrap();
    ok(r.cmd(&old).arg("start"));
    r.pass(&mut r.cmd(&old));
    let scratch = Scratch::open_live_in(&r.root, Some(home.join("run"))).unwrap();
    let end = || Instant::now() + Duration::from_secs(5);
    let ping = || socket::ping(&scratch, end());
    let calls = [
        ("codex", "post-tool-use", "PostToolUse"),
        ("claude-code", "post-tool-batch", "PostToolBatch"),
    ];
    let tools = || {
        calls.map(|(harness, name, event)| {
            let mut hook = r.cmd(&old)
                .args(["hook", harness, name])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let input = squeal_json::to_string(&squeal_json::object! {
                "cwd" => r.root.to_str().unwrap(),
                "session_id" => harness,
                "hook_event_name" => event,
                "tool_name" => "Read", "tool_input" => squeal_json::object! {}, "tool_calls" => squeal_json::array![]
            });
            hook.stdin.take().unwrap()
                .write_all(input.as_bytes()).unwrap();
            hook
        })
    };
    for child in tools() {
        assert!(child.wait_with_output().unwrap().status.success());
    }
    let owner = ping().unwrap();
    socket::call(&scratch, &owner, &Request::Shutdown, end())
        .unwrap()
        .unwrap();
    let lifetime = fs::File::open(scratch.lifetime_lock().unwrap()).unwrap();
    let wait = || {
        let by = Instant::now() + Duration::from_secs(10);
        while lifetime.try_lock().is_err() {
            assert!(Instant::now() < by, "unselected daemon still serving");
            std::thread::sleep(Duration::from_millis(100));
        }
        lifetime.unlock().unwrap();
    };
    wait();
    fs::remove_file(&current).unwrap();
    // The updater holds the launch lock from shutdown through publication.
    for rollback in [false, true] {
        symlink(&selected, &current).unwrap();
        let lock = fs::File::open(scratch.launch_lock().unwrap()).unwrap();
        lock.lock().unwrap();
        let hooks = tools();
        std::thread::sleep(Duration::from_millis(100));
        fs::remove_file(&current).unwrap();
        if !rollback {
            symlink("versions/next", &current).unwrap();
        }
        drop(lock);
        let outputs = hooks.map(|hook| hook.wait_with_output().unwrap());
        assert!(
            ping().is_err(),
            "old daemon relaunched, rollback={rollback}"
        );
        for out in outputs {
            assert!(out.status.success() && out.stdout.is_empty(), "{out:?}");
        }
        if !rollback {
            fs::remove_file(&current).unwrap();
        }
    }
    // Even an already running daemon must give up its worktrees on deselection.
    symlink(&selected, &current).unwrap();
    for child in tools() {
        assert!(child.wait_with_output().unwrap().status.success());
    }
    assert!(ping().is_ok());
    fs::write(r.root.join("a.test.mjs"), "throw Error('after switch');").unwrap();
    let mut heard = [0; 2];
    let by = Instant::now() + Duration::from_secs(20);
    for round in 0.. {
        for (i, hook) in tools().into_iter().enumerate() {
            let out = hook.wait_with_output().unwrap();
            assert!(out.status.success());
            heard[i] += usize::from(String::from_utf8_lossy(&out.stdout).contains("FAIL"));
        }
        if heard.iter().all(|n| *n > 0) {
            for hook in tools() {
                assert!(hook.wait_with_output().unwrap().stdout.is_empty());
            }
            break;
        }
        assert!(Instant::now() < by, "failure not heard: {heard:?}");
        if round % 2 == 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    assert_eq!(heard, [1, 1]);
    fs::remove_file(&current).unwrap();
    wait();
}
