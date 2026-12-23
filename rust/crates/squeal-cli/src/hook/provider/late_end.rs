//! 032-510: the waiter of a Stop records the end of that turn when the fast
//! Stop could not. Beside the wait, so nothing about the wait changes.
use super::*;
use squeal_daemon::invocation::LateEnd;
use std::time::SystemTime;

/// Claude kills the fast Stop 2 s after it started both. Only then is a turn
/// that is still open proof that the fast Stop left no end behind.
const FAST_STOP: Duration = Duration::from_millis(2250);
const LOOK: Duration = Duration::from_millis(500);

/// These run while the session stops or rests. All others prove it works.
pub(super) fn at_stop(event: &Event) -> bool {
    use Event::*;
    matches!(event, Wait { .. } | Stop { .. } | StopSlow { .. })
}

/// A main Claude session is at work, or is about to be told to go on. Only
/// its waiter reads this. Losing it must not cost the hook.
pub(super) fn keep_going(call: &Call<'_>, layout: &Scratch) {
    if call.harness == Harness::ClaudeCode
        && call.input.agent.is_none()
        && let Ok(key) = plan::key(call)
    {
        let _ = waiter_lock::keep_going(layout, &key);
    }
}

/// `entry` is this process's first moment, `until` the waiter's deadline.
pub(super) fn start(
    request: &Admission<'_>,
    scratch: &Scratch,
    entry: Instant,
    until: Instant,
) -> Option<thread::JoinHandle<()>> {
    let end = request.late_end()?;
    let (root, scratch) = (request.call().at.root.clone(), scratch.clone());
    Some(thread::spawn(move || {
        record(&end, &scratch, &root, age(entry), until)
    }))
}

fn record(end: &LateEnd, scratch: &Scratch, root: &str, age: Duration, until: Instant) {
    let Some(born) = SystemTime::now().checked_sub(age) else {
        return;
    };
    let mut next = Instant::now() + FAST_STOP.saturating_sub(age);
    let mut turn = end.open(scratch);
    while next < until && !matches!(turn, Ok(None)) {
        thread::sleep(next.saturating_duration_since(Instant::now()));
        // An unreadable store is neither an end nor another turn.
        if let Ok(now) = end.open(scratch) {
            // Ended, or moved on from this Stop's turn: not ours to end.
            if now.is_none() || turn.as_ref().is_ok_and(|was| *was != now) {
                return;
            }
            turn = Ok(now);
        }
        match (waiter_lock::went_on(scratch, &end.key, born), &turn) {
            (Ok(true), _) => return,
            // Whatever comes back, the next look reads what was recorded.
            (Ok(false), Ok(Some(turn))) => drop(attempt(end, scratch, root, turn, until)),
            _ => (),
        }
        next = Instant::now() + LOOK;
    }
}

/// Never a launch: without a serving engine there is no news to wait for.
fn attempt(
    end: &LateEnd,
    scratch: &Scratch,
    root: &str,
    turn: &Stamp,
    until: Instant,
) -> Result<()> {
    let by = until.min(Instant::now() + Duration::from_secs(2));
    let session = Session::joined(scratch.clone(), root, by)?.ok_or(MISS)?;
    let client = session.client(by);
    end.record(client, session.engine.ok_or(MISS)?, turn.clone())
}

/// How long ago Claude started this process, and with it the fast Stop. A
/// loaded host can start both long before either runs its first line. Without
/// procfs only the time since entry is known.
fn age(entry: Instant) -> Duration {
    entry.elapsed().max(process_age().unwrap_or_default())
}

fn process_age() -> Option<Duration> {
    // USER_HZ, the unit of both files on every Linux target we ship.
    let started = squeal_presence::host::read_proc_stat("self")
        .ok()??
        .start_time
        / 100.0;
    let uptime = std::fs::read_to_string("/proc/uptime").ok()?;
    let uptime: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    Duration::try_from_secs_f64(uptime - started).ok()
}
