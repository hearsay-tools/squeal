//! One-shot late-death review probe. Inject below tests/lifecycle/slow_copy.rs.
//! It deliberately does not retry a missed kill window. The parent ruled that
//! late death itself is outside normal use; only false success, a hang, or store
//! damage would block. Every setup/missed-window limitation is printed.
#![allow(unsafe_code)] // Signal only the PID read from this probe's own validated socket.
use super::*;
use std::{process::Child, time::{SystemTime, UNIX_EPOCH}};

fn epoch_us() -> i128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as i128
}

// Keep exactly the isolated environment and cwd that Repo.cli supplies.
fn isolated(r: &Repo, trace: Option<&std::path::Path>, args: &[&str]) -> Command {
    let original = r.cli();
    let mut command = Command::new("timeout");
    command.args(["--signal=KILL", "40s"]);
    if let Some(trace) = trace {
        command.args(["strace", "--kill-on-exit", "-s", "32768", "-e", "trace=write,sendto,sendmsg", "-o"]);
        command.arg(trace).arg("--");
    }
    command.arg(original.get_program()).args(original.get_args()).args(args);
    command.env_clear();
    for (key, value) in original.get_envs() {
        if let Some(value) = value { command.env(key, value); }
    }
    if let Some(cwd) = original.get_current_dir() { command.current_dir(cwd); }
    command
}

// Decode strace's C string without executing trace text. No -f: trace belongs
// only to the actual start command, not the daemon or our observation calls.
fn c_string(line: &str) -> Option<Vec<u8>> {
    let mut chars = line.as_bytes()[line.find('"')? + 1..].iter().copied().peekable();
    let mut out = Vec::new();
    loop {
        match chars.next()? {
            b'"' => return Some(out),
            b'\\' => {
                let c = chars.next()?;
                match c {
                    b'0'..=b'7' => {
                        let mut n = c - b'0';
                        for _ in 0..2 {
                            let Some(next @ b'0'..=b'7') = chars.peek().copied() else { break };
                            chars.next();
                            n = n.wrapping_mul(8).wrapping_add(next - b'0');
                        }
                        out.push(n);
                    }
                    b'n' => out.push(b'\n'), b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'), b'b' => out.push(8),
                    b'f' => out.push(12), b'v' => out.push(11),
                    other => out.push(other),
                }
            }
            c => out.push(c),
        }
    }
}

fn packets(trace: &std::path::Path) -> Vec<(u8, i64)> {
    fs::read_to_string(trace).unwrap_or_default().lines().filter_map(|line| {
        let bytes = c_string(line)?;
        let at = bytes.windows(3).position(|part| part == b"[1,")?;
        let value = squeal_json::parse(std::str::from_utf8(&bytes[at..]).ok()?).ok()?;
        let array = value.as_array()?;
        if array.len() != 6 { return None }
        Some((*bytes.get(at.checked_sub(1)?)?, array[4].as_i64()?))
    }).collect()
}

fn daemon(r: &Repo) -> Option<(i64, bool)> {
    let end = Instant::now() + Duration::from_secs(2);
    let scratch = r.layout()?;
    let owner = socket::ping(&scratch, end).ok()?;
    let stats = socket::call(&scratch, &owner, &Request::Stats, end).ok()?.ok()?;
    let pid = stats["pid"].as_i64()?;
    let active = stats["roots"].as_array().into_iter().flatten().any(|row| {
        row["worktree"].as_str() == Some(r.id.as_str())
            && row["phase"].as_str() == Some("active")
    });
    Some((pid, active))
}

fn integrity(r: &Repo) -> String {
    r.db().query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
        .unwrap_or_else(|error| format!("ERROR: {error}"))
}

fn bounded_output(r: &Repo, args: &[&str]) -> Output {
    isolated(r, None, args).output().unwrap()
}

#[test]
fn review1072_one_real_copy_killed_in_last_five_ms() {
    let r = switched();
    let trace = r.temp.path().join("start.strace");
    let stdout_path = r.temp.path().join("start.stdout");
    let stderr_path = r.temp.path().join("start.stderr");
    let before = copied(&r);
    let began = Instant::now();
    let mut child: Child = isolated(&r, Some(&trace), &["start"])
        .stdout(fs::File::create(&stdout_path).unwrap())
        .stderr(fs::File::create(&stderr_path).unwrap())
        .spawn().unwrap();
    let setup_by = Instant::now() + Duration::from_secs(8);
    let mut setup_issue = None;
    while copied(&r).is_none_or(|n| n <= 0) {
        if child.try_wait().unwrap().is_some() {
            setup_issue = Some("start exited before positive copy progress");
            break;
        }
        if Instant::now() >= setup_by {
            setup_issue = Some("no positive copy progress within 8 seconds");
            break;
        }
        thread::sleep(Duration::from_micros(100));
    }
    // Stats is fetched before the independent writer begins, and only through
    // this throwaway clone's validated socket. Never select a PID by name.
    let target = if setup_issue.is_none() { daemon(&r).map(|d| d.0) } else { None };
    if target.is_none() && setup_issue.is_none() { setup_issue = Some("could not read own daemon PID"); }
    let first_positive = copied(&r);
    let mut writing = if setup_issue.is_none() && first_positive.is_some() {
        Some(Writing::to(&r, "store.sqlite"))
    } else { None };
    let mut next_release = Instant::now() + Duration::from_secs(9);
    let mut expiry_ms = None;
    let mut killed_at_us = None;
    let mut kill_return = None;
    // This value cannot change while our independent write lock is held.
    // Read it before the timing-critical signal, rather than opening SQLite
    // after the target instant has arrived.
    let mut copied_at_kill = if writing.is_some() { copied(&r) } else { None };
    let mut moves = Vec::new();
    let setup_trace_by = Instant::now() + Duration::from_secs(2);
    while setup_issue.is_none() {
        // Ignore the short handshake pings; choose the latest long request
        // deadline emitted by the actual start. Subsequent requests at this
        // start's bound retain that same deadline.
        if let Some(expiry) = packets(&trace).into_iter().map(|(_, expiry)| expiry)
            .filter(|expiry| i128::from(*expiry) * 1000 > epoch_us() + 5_000_000).max()
        { expiry_ms = Some(expiry); }
        let Some(expiry) = expiry_ms else {
            if Instant::now() >= setup_trace_by {
                setup_issue = Some("no long request envelope decoded from strace");
                break;
            }
            thread::sleep(Duration::from_millis(1));
            continue;
        };
        let due = i128::from(expiry) * 1000 - 2000;
        let remaining = due - epoch_us();
        if remaining <= 3000 {
            while epoch_us() < due { std::hint::spin_loop(); }
            let pid = target.unwrap();
            killed_at_us = Some(epoch_us());
            // Exactly one signal, to the PID obtained from our own daemon.
            kill_return = Some(unsafe { libc::kill(pid as i32, libc::SIGKILL) });
            break;
        }
        if Instant::now() >= next_release && remaining > 4_000_000 {
            let prior = copied(&r);
            drop(writing.take());
            let copy_by = Instant::now() + Duration::from_secs(1);
            while copied(&r).is_some_and(|n| Some(n) <= prior) && Instant::now() < copy_by {
                thread::sleep(Duration::from_micros(100));
            }
            let now = copied(&r);
            moves.push(now);
            if now.is_none() {
                setup_issue = Some("copy completed before the single kill window; not retried");
                break;
            }
            writing = Some(Writing::to(&r, "store.sqlite"));
            copied_at_kill = copied(&r);
            next_release = Instant::now() + Duration::from_secs(9);
        }
        if child.try_wait().unwrap().is_some() {
            setup_issue = Some("start exited before the single kill window; not retried");
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    drop(writing.take());
    let status = child.wait().unwrap(); // GNU timeout bounds this child to 40 s.
    let elapsed_ms = began.elapsed().as_millis() as i64;
    let stdout = fs::read_to_string(&stdout_path).unwrap();
    let stderr = fs::read_to_string(&stderr_path).unwrap();
    let after = copied(&r);
    let live_after = daemon(&r);
    let check = integrity(&r);
    let delta_us = expiry_ms.zip(killed_at_us).map(|(expiry, killed)| i128::from(expiry) * 1000 - killed);
    let hit_window = delta_us.is_some_and(|delta| (0..=5000).contains(&delta)) && kill_return == Some(0);
    let trace_packets = packets(&trace);
    println!("REVIEW1072_E2E {}", squeal_json::to_string(&squeal_json::object! {
        "case" => "one-real-copy-late-death",
        "setupIssue" => setup_issue,
        "targetPid" => target,
        "requestExpiryMs" => expiry_ms,
        "killAtEpochUs" => killed_at_us.map(|n| n as i64),
        "killBeforeExpiryUs" => delta_us.map(|n| n as i64),
        "killReturn" => kill_return.map(i64::from),
        "windowVerified" => hit_window,
        "copyBefore" => before,
        "copyFirstPositive" => first_positive,
        "copyAtKill" => copied_at_kill,
        "copyAfter" => after,
        "copyBursts" => moves.iter().map(|v| (*v).into()).collect::<Vec<squeal_json::Value>>(),
        "elapsedMs" => elapsed_ms,
        "exitCode" => status.code().map(i64::from),
        "stdout" => stdout,
        "stderr" => stderr,
        "daemonAfterPid" => live_after.map(|v| v.0),
        "activeAfter" => live_after.map(|v| v.1),
        "integrity" => check.clone(),
        "tracedRequests" => trace_packets.len() as i64,
        "requestTags" => trace_packets.iter().map(|(tag, _)| i64::from(*tag).into()).collect::<Vec<squeal_json::Value>>()
    }));
    // Close all probe store readers, stop any surviving/replacement owner,
    // and prove a fresh ordinary start really has an active registration.
    let stop = bounded_output(&r, &["stop"]);
    let restart = bounded_output(&r, &["start"]);
    let restart_live = daemon(&r);
    let after_restart_check = integrity(&r);
    println!("REVIEW1072_E2E_FOLLOWUP {}", squeal_json::to_string(&squeal_json::object! {
        "stopExit" => stop.status.code().map(i64::from),
        "startExit" => restart.status.code().map(i64::from),
        "startStdout" => String::from_utf8_lossy(&restart.stdout).into_owned(),
        "startStderr" => String::from_utf8_lossy(&restart.stderr).into_owned(),
        "daemonPid" => restart_live.map(|v| v.0),
        "active" => restart_live.map(|v| v.1),
        "integrity" => after_restart_check.clone()
    }));
    assert!(elapsed_ms < 40_000, "original start reached the 40-second watchdog");
    assert_eq!(check, "ok", "store integrity after the one kill");
    if status.success() { assert!(live_after.is_some_and(|v| v.1), "original start claimed success without active work"); }
    assert!(restart.status.success(), "followup start: {restart:?}");
    assert!(restart_live.is_some_and(|v| v.1), "followup claimed success without active work");
    assert_eq!(after_restart_check, "ok");
    if !hit_window {
        println!("REVIEW1072_E2E_UNVERIFIED single late-death timing window missed or unavailable; no retry");
    }
}
