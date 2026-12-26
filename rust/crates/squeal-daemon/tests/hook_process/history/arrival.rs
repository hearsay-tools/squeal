//! 032-247: one private StopSlow crosses to a linked Ready, then its first engine.
//! A stable RecordWait row, the original group deadline and one terminal hold.
//! D15 allows asking a group the private pair could not dispatch.
use super::*;
use rustix::{
    fd::OwnedFd,
    fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags},
    process::{Pid, PidfdFlags, Signal, getpid, pidfd_open, pidfd_send_signal},
};
use std::{
    mem::MaybeUninit,
    path::Path,
    thread,
    time::{Duration, Instant},
};

#[track_caller]
fn arrival_barrier(done: impl FnMut() -> bool) {
    crate::poll::until(Instant::now() + Duration::from_secs(3), 5, done);
}

// Only under with_clone's exclusive subreaper. Pin before checking both
// executable and parent. Never signal a bare PID. Family cleans up on panic.
struct Child(Pid, OwnedFd);
impl Child {
    fn only(parent: Pid, exe: &Path) -> Self {
        let mut ids = Vec::new();
        for task in fs::read_dir(children::process(parent).join("task")).unwrap() {
            let list = fs::read_to_string(task.unwrap().path().join("children")).unwrap();
            for id in list.split_whitespace() {
                ids.push(Pid::from_raw(id.parse().unwrap()).unwrap());
            }
        }
        let [id] = ids[..] else {
            panic!("expected one child: {ids:?}")
        };
        let fd = pidfd_open(id, PidfdFlags::empty()).unwrap();
        children::host(id, parent, exe);
        Self(id, fd)
    }

    fn state(&self, state: &str) {
        let path = children::process(self.0).join("status");
        arrival_barrier(|| fs::read_to_string(&path).unwrap().contains(state));
    }

    fn pause(&self) {
        pidfd_send_signal(&self.1, Signal::STOP).unwrap();
        self.state("State:\tT");
    }

    fn resume(&self) {
        pidfd_send_signal(&self.1, Signal::CONT).unwrap();
    }
}

// The CLI remains paused. Only the private pair can now take and release lifetime.
// This is an ownership barrier, not a count of internal group requests.
fn private_step(pair: &Pair<'_>, child: &Child) {
    let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).unwrap();
    let wd = inotify::add_watch(
        &fd,
        pair.scratch.lifetime_lock().unwrap(),
        WatchFlags::CLOSE_WRITE,
    )
    .unwrap();
    child.resume();
    let mut buffer = [MaybeUninit::uninit(); 512];
    let mut events = inotify::Reader::new(&fd, &mut buffer);
    arrival_barrier(|| match events.next() {
        Ok(e) => {
            assert_eq!(e.wd(), wd);
            assert!(e.events().contains(ReadFlags::CLOSE_WRITE));
            true
        }
        Err(rustix::io::Errno::AGAIN) => false,
        Err(e) => panic!("lifetime watch: {e}"),
    });
    // Don't freeze the issuer inside teardown. No lock spans a process wait.
    drained(pair);
    child.pause();
}

fn drained(pair: &Pair<'_>) {
    let by = Instant::now() + Duration::from_secs(2);
    squeal_daemon::launch::with_private_entry(pair.scratch, by, || false, |_| ()).unwrap();
}

#[derive(PartialEq)]
struct State {
    epoch: u64,
    handoff: Option<consumers::HandoffStamp>,
    turn: consumers::Turn,
    record: Option<i64>,
    delivered: Option<i64>,
}

fn snapshot(pair: &Pair<'_>, pin: &Pin) -> std::io::Result<State> {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let stamp = consumers::preflight(tx, pin.key(), Some(pin), Codex)?.unwrap();
        assert!(&stamp.generation == pin.generation());
        let sole = |pattern: &str| {
            tx.query_row(
                "SELECT count(*), max(rowid) FROM meta WHERE key GLOB ?",
                [pattern],
                |r| {
                    assert!(r.get::<_, i64>(0)? <= 1);
                    r.get::<_, Option<i64>>(1)
                },
            )
        };
        let record = sole("stop-wait:*")?;
        assert_eq!(record.is_some(), pin.read(tx, Slot::StopWait)?.waits(Codex));
        let row = consumers::candidates(tx, &pin.key().identity().worktree_id)?
            .into_iter()
            .find(|row| row.pin == *pin)
            .unwrap();
        Ok(State {
            epoch: stamp.turn,
            handoff: pin.handoff_stamp(tx)?,
            turn: pin.turn(tx)?,
            record,
            delivered: row.last_delivered_at,
        })
    })
}

fn record_wait(pair: &Pair<'_>, pin: &Pin, slow: &mut command::Call) -> State {
    arrival_barrier(|| {
        slow.assert_running();
        match snapshot(pair, pin) {
            Ok(s) => s.record.is_some(),
            // As in waiting.rs only the read-only WAL probe may race recovery.
            Err(e)
                if e.get_ref()
                    .and_then(|e| e.downcast_ref::<rusqlite::Error>())
                    .and_then(rusqlite::Error::sqlite_error_code)
                    == Some(rusqlite::ErrorCode::DatabaseBusy) =>
            {
                false
            }
            Err(e) => panic!("private RecordWait: {e}"),
        }
    });
    drained(pair);
    let s = snapshot(pair, pin).unwrap();
    assert!(s.record.is_some() && s.turn.idle.is_none());
    s
}

fn launch_peer(pair: &mut Pair<'_>) -> Live {
    let payload = inputs::session_start("peer", pair.roots[1].name(), "startup");
    let mut call = pair.native(1, Codex, "session-start", payload, Broken);
    pair.launcher.wait(2, &mut call);
    pair.launcher.release();
    let out = call.finish();
    assert_eq!((out.code, out.err), (0, String::new()));
    let d = pair.connect(2, 1);
    pair.produced(&d, 1, 0, 0);
    d
}

/// How long the slow Stop waits for its suite. Two daemons start inside this
/// time, which took a busy machine over 6 s. A suite that ends ends the wait, so
/// only the open one waits it out.
fn limit(open: bool) -> Duration {
    Duration::from_secs(if open { 12 } else { 30 })
}

fn prepare(pair: &mut Pair<'_>, open: bool) -> Pin {
    let path = pair.roots[0].path.join("squeal.config.json");
    let config = fs::read_to_string(&path).unwrap();
    let policy = format!(
        r#"{{"stop":{{"slowWaitMs":{}}},"checks":[{{"name":"suite","runner":"nodeTest","at":"stop"}}],"#,
        limit(open).as_millis()
    );
    let config = config.replacen('{', &policy, 1);
    fs::write(&path, &config).unwrap();
    let d = empty_start(pair);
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
    // The existing 'crash' gate cannot finish. Shutdown leaves a stale pass
    // and open suite, not a current failure which would hold while private.
    pair.roots[0].edit("crash", "required");
    pair.asked(&d, 0);
    pair.roots[0].until(&d.server, |v| {
        v["observation"]["revision"] == 1 && v["files"][0]["phase"] == "running"
    });
    pair.shutdown(d);
    if open {
        fs::write(
            path,
            config.replace("lookup-then-run-missing", "lookup-only"),
        )
        .unwrap();
    } else {
        pair.roots[0].edit("broken", "after-shutdown");
    }
    pin
}

/// 032-394: the run the retired engine left unfinished is owed. Even
/// under lookup-only it runs once after the start (0.1.812 handover), and
/// the 'crash' gate holds it. Returns the pid its one start wrote to the new
/// registration's temp: a second dispatch would write another.
fn gated(pair: &Pair<'_>, d: &Live) -> String {
    // Queued at the first publication, then dispatched: wait for the run.
    let v = pair.roots[0].until(&d.server, |v| {
        v["observation"]["ready"].as_bool() == Some(true) && v["files"][0]["phase"] == "running"
    });
    let file = &v["files"][0];
    assert_eq!(v["observation"]["revision"], 2);
    assert_eq!(file["current"].as_bool(), Some(false));
    assert_eq!(file["known"]["revision"], 0);
    let socket = pair.scratch.socket().unwrap();
    let owners = socket.with_file_name(format!("owners-{}", pair.scratch.clone_id()));
    let mark = pair.roots[0].temp(&owners).join("crash");
    let mut pid = String::new();
    arrival_barrier(|| {
        pid = fs::read_to_string(&mark).unwrap_or_default();
        !pid.is_empty()
    });
    pid
}

fn arrival(open: bool) {
    fixture::with_clone(|pair| {
        let pin = prepare(pair, open);
        let event = active_stop(pair);
        let before = snapshot(pair, &pin).unwrap();
        assert_eq!((before.record, before.delivered), (None, None));
        let sink = if open { Capture } else { Disconnect };
        let mut slow = pair.native(0, Codex, "stop-slow", event.clone(), sink);
        let recorded = record_wait(pair, &pin, &mut slow);
        assert!(recorded.epoch == before.epoch && recorded.turn == before.turn);
        let dev = Path::new(command::DEV).canonicalize().unwrap();
        let cli = Child::only(getpid(), &dev);
        cli.pause();
        let child = Child::only(cli.0, &dev);
        child.pause();
        check(pair, "stop", event.clone(), "");
        let ended = Instant::now();
        let handoff = snapshot(pair, &pin).unwrap();
        assert_eq!(
            (handoff.epoch, handoff.record),
            (before.epoch, recorded.record)
        );
        let idle = handoff.turn.idle.as_ref().unwrap();
        assert_eq!(
            (idle.revision, idle.handoff_at),
            (Some(1), Some(handoff.handoff.unwrap().at()))
        );
        assert_eq!(handoff.turn.holds, 0);
        let earliest = Instant::now();
        private_step(pair, &child);
        let d = launch_peer(pair);
        let peer = debt(pair, &pair.key(1, "peer", "main"), Codex, true, false);
        assert!(snapshot(pair, &pin).unwrap() == handoff);
        // Cross Slow::accepts' 2 s look-back. A restarted observation could
        // no longer accept this End. Don't infer readiness from elapsed time.
        thread::sleep(Duration::from_millis(2001).saturating_sub(ended.elapsed()));
        let arrival = Instant::now();
        child.resume();
        child.state("State:\tZ"); // child exited, parent cannot have polled yet
        assert!(snapshot(pair, &pin).unwrap() == handoff);
        assert_eq!(pair.stats(&d)["roots"].as_array().unwrap().len(), 1);
        let other = inputs::session_start("other", pair.roots[0].name(), "startup");
        lost_live(pair, 0, Codex, "session-start", other);
        pair.bind(&d, 0);
        let owed = if open {
            Some(gated(pair, &d))
        } else {
            pair.produced(&d, 0, 2, 1);
            slow.disconnect();
            None
        };
        assert!(snapshot(pair, &pin).unwrap() == handoff);
        assert!(earliest.elapsed() < limit(open));
        cli.resume();
        let out = slow.finish();
        let finished = Instant::now();
        assert_eq!((out.code, out.err), (0, String::new()));
        let taken = snapshot(pair, &pin).unwrap();
        assert_eq!((taken.epoch, taken.turn.holds), (before.epoch + 1, 1));
        assert!(taken.turn.idle.is_none() && taken.handoff.is_none());
        assert_eq!(taken.record, recorded.record);
        if open {
            // Even resetting only the group deadline at arrival would finish too late.
            assert!(finished >= earliest + limit(open));
            assert!(finished < arrival + limit(open));
            assert_eq!(Some(gated(pair, &d)), owed, "owed work ran again");
            assert_eq!(
                out.out.unwrap(),
                to_string(&object! {"decision"=>"block","reason"=>OPEN})
            );
        } else {
            // The engine's result ended it, not its time.
            assert!(finished < earliest + limit(open));
            assert!(out.out.is_none() && taken.delivered.is_none());
        }
        check(pair, "stop-slow", event, "");
        assert!(snapshot(pair, &pin).unwrap() == taken);
        if !open {
            let prompt = input(pair, "UserPromptSubmit");
            let owed = context("UserPromptSubmit", FAILURE);
            check(pair, "user-prompt-submit", prompt.clone(), &owed);
            let paid = snapshot(pair, &pin).unwrap();
            assert!(paid.delivered.is_some() && paid.turn.holds == 0);
            check(pair, "user-prompt-submit", prompt, "");
            assert_eq!(snapshot(pair, &pin).unwrap().delivered, paid.delivered);
        }
        peer_intact(pair, &d, &peer);
        pair.shutdown(d);
    });
}

const OPEN: &str = "Squeal policy checks puts the suite group at stop and after 12 s 1 suite test file is still not current at revision 2: x.test.mjs. `squeal run suite --wait` waits for their results.
This is Stop's last hold this turn: no later Stop in it waits for the suite group, and `squeal run suite --wait` runs it and waits for its results.\n\nSQUEAL · status at revision 2
Revision 2 (changed helper.mjs, squeal.config.json).
Known failures: 0; 0 of 1 test file is current (run on the files as they are now), and `squeal status` counts the rest.
suite: 1 test file; 1 pending. Squeal runs them when the agent pauses, and Stop waits up to 12 s for them; `squeal run suite --wait 60000` runs it now and waits for its result.";

const FAILURE: &str = "SQUEAL · 1 check changed (1 test) at revision 2
Revision 2 (changed helper.mjs). No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 2
      fixed diagnostic
      at x.test.mjs:26:33

Full output: squeal why '[app] x.test.mjs > linked'";

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_to_peer_to_engine() {
    arrival(true);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn lost_live_vote() {
    arrival(false);
}
