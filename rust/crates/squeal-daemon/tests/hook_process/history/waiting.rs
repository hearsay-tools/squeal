//! 032-242: Codex Stop and its waiting entry on the same registered turn.
//! TS 0.1.811 shared/{stop,stop-decide,stop-slow}.ts: active mutes Fast
//! news, not the required hold. Slow takes the turn before handing off news.
use super::*;
use std::time::{Duration, Instant};

fn register(pair: &Pair<'_>) -> Pin {
    let header = context("SessionStart", HEADER);
    check(pair, "session-start", start(pair, "resume"), &header);
    let prompt = input(pair, "UserPromptSubmit");
    check(pair, "user-prompt-submit", prompt, "");
    let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        pair.key(0, "session", "main").resolve(tx)
    })
    .unwrap()
    .unwrap();
    assert!(paid(pair, &pin, 0).idle.is_none());
    pin
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn no_required_groups() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let pin = register(pair);
        let before = paid(pair, &pin, 0);
        let slow = |pair: &Pair<'_>| {
            check(pair, "stop-slow", input(pair, "Stop"), "");
            let after = paid(pair, &pin, 0);
            assert!(before.stamp == after.stamp && after.idle.is_none());
            assert_eq!(
                (after.seen, after.delivered),
                (before.seen, before.delivered)
            );
        };
        slow(pair);
        without_engine(pair, d, false, slow);
    });
}

struct State {
    epoch: u64,
    turn: consumers::Turn,
    record: Option<i64>,
    delivered: Option<i64>,
}

fn busy(e: &std::io::Error) -> bool {
    e.get_ref()
        .and_then(|e| e.downcast_ref::<rusqlite::Error>())
        .and_then(rusqlite::Error::sqlite_error_code)
        == Some(rusqlite::ErrorCode::DatabaseBusy)
}

fn state(pair: &Pair<'_>, pin: &Pin) -> State {
    snapshot(pair, pin).unwrap()
}

fn snapshot(pair: &Pair<'_>, pin: &Pin) -> std::io::Result<State> {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let stamp = consumers::preflight(tx, pin.key(), Some(pin), Codex)?.unwrap();
        assert!(&stamp.generation == pin.generation());
        let wait = pin.read(tx, Slot::StopWait)?;
        // stop-wait uses INSERT OR REPLACE. Require one durable record and
        // the same rowid through takeover and the next Stop. Equal-value
        // patches are no-ops, so this cannot count attempted calls.
        let (count, record): (i64, Option<i64>) = tx.query_row(
            "SELECT count(*), max(rowid)
             FROM meta WHERE key GLOB 'stop-wait:*'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        assert_eq!(count, i64::from(wait.waits(Codex)));
        let row = consumers::candidates(tx, &pin.key().identity().worktree_id)?
            .into_iter()
            .find(|r| r.pin == *pin)
            .unwrap();
        Ok(State {
            epoch: stamp.turn,
            turn: pin.turn(tx)?,
            record,
            delivered: row.last_delivered_at,
        })
    })
}

// TS reports retained current validity. Private history instead names the
// recorded match and observation revision (032-152). The fixture repairs
// the file after shutdown; a live current claim would be false.
fn failure_text(private: bool, stop: bool) -> String {
    let punctuation = if stop { ':' } else { '.' };
    // Prompt uses demoted history, not recorded Stop's matched counts.
    let tier = if private && !stop {
        "\nsuite: 1 test file; 1 not run at revision 1. Squeal has not queued them, and Stop waits up to 2 min for them; `squeal run suite --wait 60000` runs it now and waits for its result."
    } else {
        ""
    };
    let down = " No daemon is running; results are as of revision 1.";
    let (presence, stale) = if private { (down, ", stale") } else { ("", "") };
    format!("SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs){punctuation}{presence} No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.{tier}

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1{stale}
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'")
}

fn expected(private: bool) -> String {
    let (reason, status) = if private {
        (". Recorded for the suite group at revision 1: 1 matched failure: [app] x.test.mjs > linked (failed at revision 1).",
        "Recorded at revision 1; workspace not verified.
Recorded failures: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 1).
Checks (excluding setup): 2 matched, 0 pending, 0 stale, 0 unknown. File-level subset: 1 matched, 0 pending, 0 stale, 0 unknown. Listed test files: 1 matched, 0 pending, 0 stale, 0 unknown. `squeal status` shows details.
suite: 1 test file listed; 0 pending. Scheduled when the agent pauses, and Stop waits up to 2 min; `squeal run suite --wait 60000` waits for results.")
    } else {
        (
            " and the suite group ran at revision 1: 1 check fails: [app] x.test.mjs > linked.",
            "Known failures: 1 ([app] x.test.mjs > linked); all 1 test file is current (run on the files as they are now).",
        )
    };
    let news = failure_text(private, true);
    let message = format!("Squeal policy checks puts the suite group at stop{reason}
This is Stop's last hold this turn: no later Stop in it waits for the suite group, and `squeal run suite --wait` runs it and waits for its results.\n\n{news}\n{status}");
    to_string(&object! {"decision"=>"block", "reason"=>message})
}

#[derive(Clone, Copy, PartialEq)]
enum Schedule {
    Recovery,
    FastFirst,
    SlowFirst,
    Disconnect,
}

fn handoff(
    pair: &Pair<'_>,
    pin: &Pin,
    private: bool,
    schedule: Schedule,
    before: &State,
) -> (command::Output, Option<i64>) {
    assert_eq!((before.record, before.delivered), (None, None));
    let event = active_stop(pair);
    let lost = schedule == Schedule::Disconnect;
    let fast = || check(pair, "stop", event.clone(), "");
    let mut record = None;
    if schedule == Schedule::FastFirst {
        fast();
        let ended = state(pair, pin);
        assert_eq!(
            (ended.epoch, ended.record, ended.turn.holds),
            (before.epoch, None, 0)
        );
        let idle = ended.turn.idle.unwrap();
        assert_eq!(idle.revision, Some(1));
        assert!(idle.handoff_at.is_some());
        assert_eq!(idle.files, ["app\0x.test.mjs"]);
        told(pair, pin, Outcome::Pass);
    }
    if schedule == Schedule::Recovery {
        return recovery(pair, event);
    }
    let mut slow = pair.native(
        0,
        Codex,
        "stop-slow",
        event.clone(),
        if lost { Disconnect } else { Capture },
    );
    if schedule != Schedule::FastFirst {
        let deadline = Instant::now() + Duration::from_secs(3);
        let recorded = loop {
            // The read-only probe can meet WAL recovery when a private
            // owner opens. Never retry a hook or a mutation.
            match snapshot(pair, pin) {
                Ok(s) if s.record.is_some() => break s,
                Ok(_) => (),
                Err(e) if busy(&e) => (),
                Err(e) => panic!("RecordWait probe: {e}"),
            }
            slow.assert_running();
            assert!(Instant::now() < deadline, "missing RecordWait");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(recorded.epoch, before.epoch);
        assert!(recorded.turn == before.turn);
        record = recorded.record;
        slow.assert_running();
        if lost {
            slow.disconnect();
            if private {
                // Isolate stdout loss from an overlapping write. Wait for the
                // private step to drain, not for Slow (still awaiting End).
                squeal_daemon::launch::with_private_entry(pair.scratch, deadline, || false, |_| ())
                    .unwrap();
                slow.assert_running();
            }
        }
        fast();
    }
    (slow.finish(), record)
}

fn run(pair: &Pair<'_>, pin: &Pin, private: bool, schedule: Schedule) {
    let lost = schedule == Schedule::Disconnect;
    let before = state(pair, pin);
    let (output, record) = handoff(pair, pin, private, schedule, &before);
    assert_eq!((output.code, output.err), (0, String::new()));
    let after = state(pair, pin);
    assert!(after.record.is_some());
    if record.is_some() {
        assert_eq!(after.record, record);
    }
    assert_eq!((after.epoch, after.turn.holds), (before.epoch + 1, 1));
    assert!(after.turn.idle.is_none());
    assert_eq!(output.out, (!lost).then(|| expected(private)));
    assert_eq!(after.delivered.is_none(), lost);
    let heard = if lost { Outcome::Pass } else { Outcome::Fail };
    told(pair, pin, heard);
    check(pair, "stop-slow", active_stop(pair), "");
    let quiet = state(pair, pin);
    assert!(quiet.turn == after.turn);
    assert_eq!(
        (quiet.record, quiet.epoch, quiet.delivered),
        (after.record, after.epoch, after.delivered)
    );
    told(pair, pin, heard);
    let prompt = input(pair, "UserPromptSubmit");
    if lost {
        let owed = context("UserPromptSubmit", &failure_text(private, false));
        check(pair, "user-prompt-submit", prompt.clone(), &owed);
        told(pair, pin, Outcome::Fail);
    }
    check(pair, "user-prompt-submit", prompt, "");
    assert_eq!(state(pair, pin).turn.holds, 0);
}

fn required(private: bool, schedule: Schedule) {
    fixture::with_clone(|pair| {
        let path = pair.roots[0].path.join("squeal.config.json");
        let config = fs::read_to_string(&path).unwrap();
        let policy = r#"{"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],"#;
        fs::write(path, config.replacen('{', policy, 1)).unwrap();
        let d = empty_start(pair);
        let pin = register(pair);
        pair.roots[0].edit("broken", "required");
        pair.asked(&d, 0);
        pair.produced(&d, 0, 1, 1);
        if private {
            without_engine(pair, d, false, |pair| {
                pair.roots[0].edit("good", "unobserved");
                run(pair, &pin, true, schedule);
            });
        } else {
            run(pair, &pin, false, schedule);
            pair.shutdown(d);
        }
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn live_hold() {
    required(false, Schedule::SlowFirst);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_hold() {
    required(true, Schedule::FastFirst);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn live_lost_output() {
    required(false, Schedule::Disconnect);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_lost_output() {
    required(true, Schedule::Disconnect);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_during_record() {
    // Start Fast as soon as RecordWait is visible, without waiting for the
    // private writer to close. A busy lifetime probe must not lose End.
    required(true, Schedule::SlowFirst);
}

#[test]
#[ignore = "needs both explicit Node pins, Python and Linux subreaper"]
fn private_recovery() {
    required(true, Schedule::Recovery);
}

fn recovery(pair: &Pair<'_>, event: Value) -> (command::Output, Option<i64>) {
    use std::{
        io::Read,
        process::{Command, Stdio},
    };
    // SQLite's Unix WAL index: keep the dead-man switch shared and the
    // write through recovery bytes exclusive with an unbuilt index.
    let path = pair.scratch.database(StoreKind::Main).unwrap();
    let mut lock = Command::new("python3")
        .args([
            "-c",
            r#"
import fcntl, os, sys
os.umask(0o077)
f = os.open(sys.argv[1] + '-shm', os.O_CREAT | os.O_RDWR, 0o600)
fcntl.lockf(f, fcntl.LOCK_SH, 1, 128)
fcntl.lockf(f, fcntl.LOCK_EX, 3, 120)
os.ftruncate(f, 32768)
os.write(f, bytes(96))
print('!', flush=True)
sys.stdin.read()
"#,
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    lock.stdout.take().unwrap().read_exact(&mut [0]).unwrap();
    let err = writer::snapshot(pair.scratch, StoreKind::Main, |_| Ok(())).unwrap_err();
    let sql = err
        .get_ref()
        .unwrap()
        .downcast_ref::<rusqlite::Error>()
        .unwrap();
    assert_eq!(
        sql.sqlite_error().unwrap().extended_code.get(),
        rusqlite::ffi::SQLITE_BUSY_RECOVERY
    );
    let slow = pair.native(0, Codex, "stop-slow", event.clone(), Capture);
    let fast = pair.native(0, Codex, "stop", event, Capture);
    std::thread::sleep(Duration::from_millis(20));
    assert!(lock.wait().unwrap().success());
    let out = fast.finish();
    assert_eq!(
        (out.code, out.err, out.out),
        (0, String::new(), Some(String::new()))
    );
    (slow.finish(), None)
}
