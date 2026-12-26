//! Bounded process groups. A single dispatcher owns admission, hooks and deadlines.
use super::group::{GroupProcess, ProcessExit, Signal};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const KILL_GRACE_MS: u64 = 2_000;
const POLL: Duration = Duration::from_millis(5);

/// Shared permit handles. A busy pool returns `None` immediately so that
/// cancellation, deadlines and exits still make progress while waiting.
pub trait ProcessPoolSlots {
    fn try_acquire(&self) -> Option<usize>;
    fn release(&self, slot: usize);
}

type Ended<'a, U> = &'a dyn Fn(&U, &ProcessExit, bool);

/// Hooks run synchronously on the dispatching thread and should not block.
pub struct ProcessPoolOptions<'a, U> {
    pub concurrency: Option<usize>,
    pub slots: Option<&'a dyn ProcessPoolSlots>,
    pub timeout_ms: Option<u64>,
    pub kill_grace_ms: u64,
    pub cancel: Option<&'a AtomicBool>,
    pub should_continue: Option<&'a dyn Fn() -> bool>,
    pub before_signal: Option<&'a dyn Fn(&U)>,
    /// Receives the unit, its exit and whether the pool signalled it.
    pub ended: Option<Ended<'a, U>>,
    pub cleanup: Option<&'a dyn Fn(&U)>,
}

impl<U> Default for ProcessPoolOptions<'_, U> {
    fn default() -> Self {
        Self {
            concurrency: None,
            slots: None,
            timeout_ms: None,
            kill_grace_ms: KILL_GRACE_MS,
            cancel: None,
            should_continue: None,
            before_signal: None,
            ended: None,
            cleanup: None,
        }
    }
}

#[derive(Debug)]
pub struct UnitExit {
    pub exit: ProcessExit,
    pub signalled: bool,
}

#[derive(Debug, Default)]
pub struct ProcessPoolResult {
    pub expired: bool,
    pub cancelled: bool,
    /// In submission order. Units never started have no entry.
    pub units: Vec<UnitExit>,
}

/// A slot that is taken, until this drops.
pub struct Permit<'a>(&'a dyn ProcessPoolSlots, pub usize);
impl<'a> Permit<'a> {
    pub fn take(slots: &'a dyn ProcessPoolSlots) -> Option<Self> {
        slots.try_acquire().map(|id| Self(slots, id))
    }
}
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.release(self.1);
    }
}

struct Started<'a, U> {
    unit: &'a U,
    cleanup: Option<&'a dyn Fn(&U)>,
    permit: Option<Permit<'a>>,
}

impl<U> Drop for Started<'_, U> {
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup {
            cleanup(self.unit);
        }
        // The permit drops after cleanup, including on unwind from start or ended.
    }
}

struct Running<'a, U> {
    index: usize,
    process: GroupProcess,
    started: Started<'a, U>,
    signal_error: Option<String>,
}

impl<U> Running<'_, U> {
    fn signal(&mut self, signal: Signal) {
        if let Err(e) = self.process.kill(signal) {
            self.signal_error = Some(format!("unit {} signal {signal:?}: {e}", self.index));
        }
    }
}

struct Deadline<'a> {
    start: Instant,
    timeout: Option<Duration>,
    cancel: Option<&'a AtomicBool>,
}

impl Deadline<'_> {
    fn cancelled(&self) -> bool {
        self.cancel.is_some_and(|c| c.load(Ordering::Acquire))
    }

    fn expired(&self) -> bool {
        self.timeout
            .is_some_and(|limit| self.start.elapsed() >= limit)
    }
}

/// Start at most `concurrency` units, each under its slot until after cleanup.
/// No extra worker threads are needed beyond the groups' own exit waiters.
pub fn run_process_pool<U>(
    units: &[U],
    options: &ProcessPoolOptions<'_, U>,
    mut start: impl FnMut(&U, Option<usize>) -> GroupProcess,
) -> ProcessPoolResult {
    let deadline = Deadline {
        start: Instant::now(),
        timeout: options.timeout_ms.map(Duration::from_millis),
        cancel: options.cancel,
    };
    let width = options.concurrency.unwrap_or(units.len()).max(1);
    let mut running: Vec<Running<U>> = Vec::new();
    let mut finished = Vec::new();
    let mut next = 0;
    let mut result = ProcessPoolResult::default();
    let mut term_at: Option<Instant> = None;
    let mut stopped = false;
    loop {
        running.retain_mut(|active| {
            let Some(mut exit) = active.process.try_wait() else {
                return true;
            };
            if let Some(error) = active.signal_error.take() {
                exit.error = Some(error);
            }
            if let Some(ended) = options.ended {
                ended(active.started.unit, &exit, stopped);
            }
            finished.push((
                active.index,
                UnitExit {
                    exit,
                    signalled: stopped,
                },
            ));
            false
        });
        // A stop can race a completed exit between polls. Only signal groups
        // still running, and do not expire a pool whose last unit finished.
        if running.is_empty() && next == units.len() && !finished.is_empty() {
            break;
        }
        if !stopped && (deadline.cancelled() || deadline.expired()) {
            stopped = true;
            result.cancelled = deadline.cancelled();
            result.expired = !result.cancelled;
            for active in &mut running {
                if let Some(before) = options.before_signal {
                    before(active.started.unit);
                }
                active.signal(Signal::TERM);
            }
            term_at = Some(Instant::now());
        }
        if term_at
            .is_some_and(|sent| sent.elapsed() >= Duration::from_millis(options.kill_grace_ms))
        {
            for active in &mut running {
                active.signal(Signal::KILL);
            }
            term_at = None;
        }
        if !stopped && next < units.len() && running.len() < width {
            let keep_going = || options.should_continue.is_none_or(|check| check());
            if !keep_going() {
                next = units.len();
                continue;
            }
            let permit = options.slots.and_then(Permit::take);
            if options.slots.is_none() || permit.is_some() {
                if deadline.cancelled() || deadline.expired() {
                    continue;
                }
                if permit.is_some() && !keep_going() {
                    next = units.len();
                    continue;
                }
                let started = Started {
                    unit: &units[next],
                    cleanup: options.cleanup,
                    permit,
                };
                let process = start(started.unit, started.permit.as_ref().map(|p| p.1));
                running.push(Running {
                    index: next,
                    process,
                    started,
                    signal_error: None,
                });
                next += 1;
                continue;
            }
        }
        if running.is_empty() && (stopped || next == units.len()) {
            break;
        }
        let until_deadline = if stopped { None } else { deadline.timeout };
        let pause = until_deadline
            .map(|d| d.saturating_sub(deadline.start.elapsed()))
            .unwrap_or(POLL);
        std::thread::sleep(POLL.min(pause));
    }
    finished.sort_unstable_by_key(|(index, _)| *index);
    result.units = finished.into_iter().map(|(_, unit)| unit).collect();
    result
}
