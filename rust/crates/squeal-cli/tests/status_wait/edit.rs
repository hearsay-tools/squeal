//! 032-1132: a pathless wait is about edit moves, not every active key.
use super::{Repo, pace};
use squeal_json::Value;
use std::{
    fs,
    time::{Duration, Instant},
};

#[test]
fn a_requested_baseline_file_does_not_hold_an_edit() {
    let r = Repo::new();
    pace::blocked(&r, "other.test.mjs", "");
    r.run(&["start"], 0);
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    let held = r.status(&["--wait=600", "other.test.mjs"], 3);
    assert_eq!(held["selection"]["reason"], "pending", "{held}");
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('edit',()=>{});",
    )
    .unwrap();
    let v = r.status(&["--wait=3000"], 0);
    pace::release(&r);
    assert_eq!(v["wait"]["outcome"], "quiet", "{}", v["wait"]);
    assert_eq!(v["wait"]["edit"]["pending"], Value::Int(0));
    assert_eq!(v["testFileCounts"]["pending"], Value::Int(1));
}

#[test]
fn a_new_file_is_never_an_empty_window_before_listing() {
    let r = pace::ready();
    pace::blocked(&r, "new.test.mjs", "throw Error('new failure');");
    let (child, start) = pace::spawn(&r, &["--wait=10000"]);
    let end = Instant::now() + Duration::from_secs(8);
    loop {
        let v = r.status(&[], 0);
        if v["testFileCounts"]["pending"] == Value::Int(1) {
            break;
        }
        assert!(Instant::now() < end, "{v}");
        std::thread::sleep(Duration::from_millis(30));
    }
    let timed = r.status(&["--wait=500"], 0);
    pace::release(&r);
    let (code, v, line) = pace::finish(child);
    assert_eq!(timed["wait"]["outcome"], "timeout");
    assert_eq!(timed["wait"]["edit"]["pending"], Value::Int(1));
    assert_eq!(code, Some(0));
    assert_eq!(v["wait"]["outcome"], "news", "{line} {:?}", start.elapsed());
    assert_eq!(v["wait"]["edit"]["testFiles"], Value::Int(1));
    assert_eq!(v["wait"]["transitions"], Value::Int(1));
}

#[test]
fn a_failure_outside_the_window_is_counted_but_does_not_end_the_wait() {
    use super::relay::{REFRESH, Relay};
    let r = Repo::new();
    pace::blocked_on(&r, "other.test.mjs", "throw Error('unrelated');", "other");
    r.run(&["start"], 0);
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    let none = r.status(&["--wait=5000"], 0);
    assert_eq!(none["wait"]["edit"]["testFiles"], Value::Int(0));
    assert_eq!(none["wait"]["nothingRunsByItself"], Value::Bool(true));
    r.status(&["--wait=600", "other.test.mjs"], 3);
    pace::blocked(&r, "x.test.mjs", "");
    let gate = r.home.join("other");
    let relay = Relay::new(&r, move |seen| {
        if seen.tag == REFRESH {
            fs::write(&gate, "").unwrap();
        }
        false
    });
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", relay.runtime())
        .args(["status", "--json", "--wait=3000"])
        .output()
        .unwrap();
    pace::release(&r);
    relay.drain();
    assert_eq!(out.status.code(), Some(0));
    let v = squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let wait = &v["wait"];
    assert_eq!(wait["outcome"], "timeout", "{wait}");
    assert_eq!(wait["transitions"], Value::Int(0));
    assert_eq!(wait["edit"]["pending"], Value::Int(1), "{v}");
    assert_eq!(wait["edit"]["otherTransitions"], Value::Int(1), "{v}");
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("1 transition of other checks")
    );
}

#[test]
fn told_sessions_have_distinct_starts_but_both_hold_an_unresolved_edit() {
    let r = pace::ready();
    let register = |name| {
        let output = super::queue::hook(&r, name, "session-start", "SessionStart");
        assert!(output.contains("registered at revision"), "{output}");
    };
    register("a");
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('step',()=>{});",
    )
    .unwrap();
    let step = r.status(&["--wait=10000", "x.test.mjs"], 0);
    pace::armed(&r);
    register("b");
    let wait = |session: &str| {
        let out = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .env("CLAUDE_CODE_SESSION_ID", session)
            .args(["status", "--json", "--wait=750"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        let v = squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
        assert_eq!(v["wait"]["outcome"], "timeout", "{v}");
        assert_eq!(v["wait"]["edit"]["pending"], Value::Int(1), "{v}");
        v
    };
    let (a, b) = (wait("a"), wait("b"));
    pace::release(&r);
    assert_eq!(a["wait"]["edit"]["since"], step["revision"]);
    assert_eq!(b["wait"]["edit"]["since"], b["revision"]);
}

#[test]
fn a_move_can_close_and_reopen_before_the_first_page() {
    use super::relay::Relay;
    use std::{process::Stdio, sync::mpsc};
    let r = pace::ready();
    super::queue::hook(&r, "a", "session-start", "SessionStart");
    pace::blocked(&r, "x.test.mjs", "throw Error('first');");
    let first = r.status(&["--wait=500", "x.test.mjs"], 3);
    assert_eq!(first["selection"]["reason"], "pending");
    let (page, arrived) = mpsc::channel();
    let resume = r.home.join("resume");
    let relay = Relay::replying(&r, move |call, before| {
        if call.body.contains("[\"page\",") && !before.iter().any(|c| c.body.contains("[\"page\","))
        {
            page.send(()).unwrap();
            let end = Instant::now() + Duration::from_secs(8);
            while !resume.exists() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        None
    });
    let wait = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", relay.runtime())
        .env("CLAUDE_CODE_SESSION_ID", "a")
        .args(["status", "--json", "--wait=15000"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    arrived.recv_timeout(Duration::from_secs(8)).unwrap();
    pace::release(&r);
    let failed = r.status(&["--wait=5000", "x.test.mjs"], 1);
    assert_eq!(failed["revision"], first["revision"]);
    pace::blocked_on(&r, "x.test.mjs", "", "second");
    let later = r.status(&["--wait=500", "x.test.mjs"], 3);
    assert_ne!(later["revision"], first["revision"]);
    assert_eq!(later["selection"]["reason"], "pending");
    fs::write(r.home.join("resume"), "").unwrap();
    let (code, v, line) = pace::finish(wait);
    fs::write(r.home.join("second"), "").unwrap();
    relay.drain();
    assert_eq!(code, Some(0));
    let wait = &v["wait"];
    assert_eq!(wait["outcome"], "news", "{wait} {line}");
    assert_eq!(wait["transitions"], Value::Int(1));
    assert_eq!(wait["edit"]["otherTransitions"], Value::Int(0));
    assert_eq!(wait["edit"]["testFiles"], Value::Int(1));
    assert_eq!(wait["edit"]["pending"], Value::Int(0));
}

/// 032-1406. The result lands just after a look. The wait tells it soon, not at
/// the next look a second later, and it has made no more looks for that.
#[test]
fn a_stored_result_ends_the_wait_soon() {
    told_soon(0);
}

/// The same when the looks that follow meet the save and prove nothing, as
/// beside the longer checks of a container.
#[test]
fn a_look_that_proves_nothing_is_soon_followed_by_another() {
    told_soon(2);
}

fn told_soon(unproven: usize) {
    use super::{boundary::spawn_via, relay::*};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let r = pace::ready();
    pace::blocked(&r, "x.test.mjs", "throw Error('broken');");
    r.status(&["--wait=400", "x.test.mjs"], 3);
    let db = r.root.join(".git/squeal/store.sqlite");
    let newest = move || -> i64 {
        let db = rusqlite::Connection::open(&db).unwrap();
        let sql = "SELECT COALESCE(MAX(rowid),0) FROM runs";
        db.query_row(sql, [], |row| row.get(0)).unwrap()
    };
    let before = newest();
    let (looks, home) = (AtomicUsize::new(0), r.home.clone());
    let (left, run) = (AtomicUsize::new(unproven), newest.clone());
    let relay = Relay::new(&r, move |seen| {
        // One before the edit window, then a look a second.
        if seen.tag == STATUS && looks.fetch_add(1, Ordering::Relaxed) == 3 {
            let gate = home.join("release");
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                fs::write(gate, "").unwrap();
            });
        }
        seen.checkpoint == 2
            && left.load(Ordering::Relaxed) > 0
            && run() > before
            && left.fetch_sub(1, Ordering::Relaxed) > 0
    });
    let (child, started) = spawn_via(&r, &relay, &["--wait=20000"]);
    while newest() == before {
        assert!(started.elapsed() < Duration::from_secs(15), "no run stored");
        std::thread::sleep(Duration::from_millis(2));
    }
    let stored = Instant::now();
    let (code, v, line) = pace::finish(child);
    let late = stored.elapsed();
    relay.drain();
    let why = format!("{late:?} {}\n{line}", relay.timeline());
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(v["wait"]["outcome"], "news", "{why}");
    assert!(late < Duration::from_millis(400), "{why}");
    let calls = relay.calls();
    let looks = calls.iter().filter(|c| c.tag == STATUS).count();
    assert!(looks <= 6 + unproven, "{looks} looks: {why}");
    let moved = calls.iter().filter(|c| c.moved).count();
    assert_eq!(moved, unproven, "{why}");
}

/// The daemon always says that a look can prove the verdict, and none does, as
/// while a failed runner starts again. Each look takes 600 ms more. Looks a
/// second apart would be one each 1.6 s. Early ones add a fifth of the time.
fn looks_that_prove_nothing(seconds: u32) {
    use super::{boundary::spawn_via, relay::*};
    let r = pace::ready();
    pace::blocked(&r, "x.test.mjs", "");
    r.status(&["--wait=400", "x.test.mjs"], 3);
    let relay = Relay::telling(
        &r,
        |seen| {
            if seen.tag == STATUS {
                std::thread::sleep(Duration::from_millis(600));
            }
            false
        },
        |answer| {
            if let Some(Value::Object(seen)) = answer.get("observation") {
                let mut seen = seen.clone();
                seen.insert("failedRetrying", true);
                answer.insert("observation", seen);
            }
        },
    );
    let wait = format!("--wait={seconds}000");
    let (child, _) = spawn_via(&r, &relay, &[&wait]);
    let (code, v, line) = pace::finish(child);
    pace::release(&r);
    relay.drain();
    let calls = relay.calls();
    let looks = calls.iter().filter(|c| c.tag == STATUS).count() as u32;
    let why = format!(
        "{looks} looks in {seconds} s, {code:?} {}\n{line}",
        v["wait"]
    );
    assert_eq!(v["wait"]["outcome"], "timeout", "{why}");
    let (ordinary, early) = (seconds * 10 / 16, seconds * 10 / 30);
    assert!(looks >= ordinary * 4 / 5, "{why}");
    assert!(looks <= ordinary + early + 3, "{why}");
}

#[test]
fn early_looks_that_prove_nothing_take_a_fifth_of_the_wait() {
    looks_that_prove_nothing(30);
}

#[test]
#[ignore = "two minutes"]
fn early_looks_that_prove_nothing_take_a_fifth_of_a_long_wait() {
    looks_that_prove_nothing(120);
}
