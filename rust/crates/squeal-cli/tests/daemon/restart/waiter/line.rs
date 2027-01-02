//! 032-1429: a waiting hook sleeps on the connection of its last question and
//! asks again when the daemon closes it.
use super::super::handover::{killed::kill, start};
use super::late_end::{open, relay};
use super::resumed::{Idle, LONG, alive, end_turn};
use super::*;

/// How often its main thread went to sleep by itself.
fn sleeps(w: &Waiter) -> u64 {
    let status = fs::read_to_string(format!("/proc/{}/status", w.id())).unwrap();
    let line = status.lines().find(|l| l.starts_with("voluntary")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

/// Its pauses between two questions are of 25 ms, so one that asks goes to
/// sleep forty times in this second.
fn sleeps_on_the_line(w: &Waiter) {
    let by = Instant::now() + Duration::from_secs(20);
    loop {
        let before = sleeps(w);
        thread::sleep(Duration::from_secs(1));
        if sleeps(w) - before < 10 {
            return;
        }
        assert!(Instant::now() < by, "the waiter asks all the time");
    }
}

/// A turn that ended with nothing to wait for. Then somebody edits
/// a file, and its test runs. That is no news for this session yet.
fn asleep() -> Idle {
    let (repo, layout, key) = session();
    end_turn(&repo);
    let waiter = Waiter::parked_for(&repo, "Stop", LONG);
    sleeps_on_the_line(&waiter);
    let (listener, gate, _) = running(&repo);
    Idle {
        repo,
        layout,
        key,
        listener,
        gate: Some(gate),
        waiter,
    }
}

#[test]
fn a_later_end_of_the_turn_ends_the_sleep_and_its_news_wake_once() {
    let mut s = asleep();
    end_turn(&s.repo);
    s.gate = None;
    woke(s.woken());
    s.told_no_more();
}

/// The daemon does not hear of it, so the waiter finds it at its next question.
#[test]
fn an_end_of_the_turn_that_another_program_wrote_wakes_within_seconds() {
    let mut s = open();
    sleeps_on_the_line(&s.waiter);
    let db = db(&s.repo);
    let file = r#""app\u0000x.test.mjs""#;
    let wrote = db.execute(
        &format!(
            r#"UPDATE meta SET value=replace(value,'"in-turn"','"idle","testFiles":[{file}],
             "newTestFiles":false,"keys":{{{file}:"'||(SELECT key FROM test_file_keys
             WHERE worktree_id=?1 AND path='x.test.mjs')||'"}}') WHERE value LIKE '%"in-turn"%'"#
        ),
        [worktree(&s.repo)],
    );
    assert_eq!(wrote.unwrap(), 1);
    s.gate = None;
    let failed = Instant::now();
    woke(s.woken());
    let took = failed.elapsed();
    assert!(took < Duration::from_secs(9), "{took:?}");
    s.told_no_more();
}

#[test]
fn a_sleeping_waiter_outlives_its_daemon_and_never_holds_it_up() {
    for killed in [false, true] {
        let mut s = asleep();
        let began = Instant::now();
        if killed {
            kill(&s.repo);
        } else {
            stop(&s.repo, &[]);
        }
        assert!(began.elapsed() < Duration::from_secs(10), "{killed}");
        thread::sleep(Duration::from_millis(500));
        assert!(alive(&mut s.waiter));
        start(&s.repo);
        s.rerun();
        end_turn(&s.repo);
        s.gate = None;
        woke(s.woken());
        s.told_no_more();
    }
}

#[test]
fn a_prompt_ends_the_sleep_without_news_and_soon() {
    let mut s = asleep();
    claude(
        &s.repo,
        "user-prompt-submit",
        "UserPromptSubmit",
        object! {},
    );
    let prompted = Instant::now();
    quiet(s.woken());
    assert!(prompted.elapsed() < Duration::from_secs(2));
    assert_eq!(s.lock(), State::Free);
}

/// A daemon of before closes after each answer, and so does a full one.
#[test]
fn a_line_that_closes_at_once_is_no_reason_to_ask_sooner() {
    let (repo, layout, _) = session();
    let dir = relay::place(&repo);
    let path = dir.join(layout.socket().unwrap().file_name().unwrap());
    let (asked, done) = relay::closing(&path, &layout.socket().unwrap());
    let mut child = repo.cli();
    child.env("XDG_RUNTIME_DIR", dir.parent().unwrap());
    let w = Waiter::run(child, "waiter", "SessionStart", LONG, object! {});
    until("its first questions", &repo, || asked() > 8);
    let before = asked();
    thread::sleep(Duration::from_secs(2));
    let n = asked() - before;
    assert!((2..=9).contains(&n), "{n} questions in two seconds");
    drop(w);
    done();
}

/// Nobody needs it. Its last question is at the end of its own time, and that one
/// writes down that the session was there.
fn ends_in_time(ms: u64, in_turn: bool, restarted: bool) {
    let (repo, _, _) = session();
    if in_turn {
        claude(&repo, "user-prompt-submit", "UserPromptSubmit", object! {});
    } else {
        end_turn(&repo);
    }
    let seen = || -> i64 {
        let sql = "SELECT last_seen_at FROM consumers WHERE worktree_id=?1 AND session_id='s366'";
        let of = [worktree(&repo)];
        db(&repo).query_row(sql, of, |row| row.get(0)).unwrap()
    };
    let (before, began) = (seen(), Instant::now());
    let waiter = Waiter::start(&repo, "Stop", &ms.to_string());
    let waiter = if restarted {
        let waiter = waiter.settled(&repo, "Stop");
        stop(&repo, &[]);
        start(&repo);
        waiter
    } else {
        waiter
    };
    quiet(waiter.output());
    let (took, at) = (began.elapsed().as_millis() as u64, seen() - before);
    assert!((ms..ms + 1_900).contains(&took), "{took} ms for {ms}");
    assert!(at >= ms as i64, "last seen {at} ms after the turn");
}

#[test]
fn an_idle_waiter_ends_at_its_own_time() {
    thread::scope(|s| {
        s.spawn(|| ends_in_time(1_800, false, false));
        s.spawn(|| ends_in_time(12_000, false, false));
    });
}

#[test]
fn a_waiter_in_a_turn_ends_at_its_own_time() {
    thread::scope(|s| {
        s.spawn(|| ends_in_time(1_800, true, false));
        s.spawn(|| ends_in_time(12_000, true, false));
    });
}

#[test]
fn a_waiter_of_a_new_daemon_keeps_its_own_time() {
    ends_in_time(12_000, false, true);
}
