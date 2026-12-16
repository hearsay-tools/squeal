//! 021 D18. The remote host owns machine capacity. Daemon grants are attempt-scoped.
use crate::connect::Result;
pub use crate::connect::{AdmitAnswer, AdmitAsk, PoolTierKind};
use squeal_json::JsString;
use std::{
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering::Acquire},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
pub const ADMITTED_HOLD_MS: u64 = 30_000;
pub const ADMIT_EVERY_MS: u64 = 2_000;

/// Shared by the lanes of an in-process host. External JS hosts use their
/// own cross-process pool via Method::Admit, never this daemon's counters.
#[derive(Clone)]
pub struct MachinePool {
    slots: usize,
    background: usize,
    used: Arc<Mutex<usize>>,
}
impl MachinePool {
    pub fn new(slots: usize, background: usize) -> Self {
        Self {
            slots,
            background: background.min(slots),
            used: Arc::default(),
        }
    }
    pub fn used(&self) -> usize {
        *self.used.lock().unwrap()
    }
    fn acquire(&self, ask: &AdmitAsk) -> Option<Lease> {
        let mut used = self.used.lock().unwrap();
        let ceiling = if ask.kind == Some(PoolTierKind::Checkpoint) {
            self.slots
        } else {
            self.background
        };
        // Cap the minimum by what this tier can ever get, not what is free now.
        let want = ceiling.min(ask.want as usize);
        let least = want.min(ask.least as usize);
        let grant = ceiling.saturating_sub(*used).min(want);
        if grant == 0 || grant < least {
            return None;
        }
        *used += grant;
        Some(Lease {
            pool: self.clone(),
            grant,
        })
    }
}
pub struct Lease {
    pool: MachinePool,
    grant: usize,
}
impl Lease {
    pub fn grant(&self) -> usize {
        self.grant
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        *self.pool.used.lock().unwrap() -= self.grant;
    }
}
struct Entry {
    token: Option<JsString>,
    expires: Instant,
    lease: Lease,
}
#[derive(Default)]
struct Held {
    closed: bool,
    entries: Vec<Entry>,
}
impl Held {
    fn expire(&mut self) {
        let now = Instant::now();
        self.entries.retain(|e| e.expires > now);
    }
}
pub struct HostAdmission {
    pool: MachinePool,
    hold: Duration,
    state: Arc<(Mutex<Held>, Condvar)>,
}
impl HostAdmission {
    pub fn new(pool: MachinePool, hold: Duration) -> Self {
        let state = Arc::new((Mutex::new(Held::default()), Condvar::new()));
        let worker = state.clone();
        thread::spawn(move || {
            let (lock, changed) = &*worker;
            let mut held = lock.lock().unwrap();
            while !held.closed {
                held.expire();
                held = if let Some(first) = held.entries.first() {
                    let wait = first.expires.saturating_duration_since(Instant::now());
                    changed.wait_timeout(held, wait).unwrap().0
                } else {
                    changed.wait(held).unwrap()
                };
            }
        });
        Self { pool, hold, state }
    }
    pub fn admit(&self, ask: &AdmitAsk) -> AdmitAnswer {
        let mut held = self.state.0.lock().unwrap();
        held.expire();
        held.entries
            .retain(|e| (ask.want >= 1. || ask.token.is_some()) && e.token != ask.token);
        let mut answer = AdmitAnswer {
            grant: 0.,
            refusal: None,
            failed: None,
        };
        if !held.closed && ask.want >= 1. {
            if let Some(lease) = self.pool.acquire(ask) {
                answer.grant = lease.grant as f64;
                held.entries.push(Entry {
                    lease,
                    expires: Instant::now() + self.hold,
                    token: ask.token.clone(),
                });
                self.state.1.notify_one();
            } else {
                answer.refusal = Some("no permits available".into());
            }
        }
        answer
    }
    pub fn claim(&self, token: Option<&JsString>) -> Option<Lease> {
        let mut held = self.state.0.lock().unwrap();
        held.expire();
        let i = held
            .entries
            .iter()
            .position(|e| e.token.as_ref() == token)
            .or_else(|| (token.is_none() && !held.entries.is_empty()).then_some(0))?;
        Some(held.entries.remove(i).lease)
    }
    pub fn close(&self) {
        let mut h = self.state.0.lock().unwrap();
        h.closed = true;
        h.entries.clear();
        self.state.1.notify_one();
    }
}
impl Drop for HostAdmission {
    fn drop(&mut self) {
        self.close()
    }
}

pub type Admit = Arc<dyn Fn(&AdmitAsk) -> Result<AdmitAnswer> + Send + Sync>;
#[derive(Clone)]
pub struct AdmissionWait {
    pub cancel: Arc<AtomicBool>,
    pub stop: Arc<AtomicBool>,
    pub shutdown: Arc<AtomicBool>,
    pub exit: Arc<AtomicBool>,
    pub every: Duration,
    pub log: crate::machine_share::Log,
}
impl Default for AdmissionWait {
    fn default() -> Self {
        Self {
            cancel: Arc::default(),
            stop: Arc::default(),
            shutdown: Arc::default(),
            exit: Arc::default(),
            every: Duration::from_millis(ADMIT_EVERY_MS),
            log: Arc::new(|_| {}),
        }
    }
}
impl AdmissionWait {
    fn exiting(&self) -> bool {
        self.shutdown.load(Acquire) || self.exit.load(Acquire)
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Acquire) || self.stop.load(Acquire) || self.exiting()
    }
}
pub fn ask_for<T>(
    files: &[T],
    width: impl Fn(&T, usize) -> usize,
    background: bool,
    token: JsString,
) -> AdmitAsk {
    let over = |n| {
        files
            .iter()
            .map(|f| width(f, n))
            .max()
            .unwrap_or(1)
            .max(1)
            .min(files.len()) as f64
    };
    AdmitAsk {
        want: over(files.len()),
        least: over(1),
        kind: (!background).then_some(PoolTierKind::Checkpoint),
        token: Some(token),
    }
}
/// Drop before submitting the run gives the grant back, including a late
/// reply whose receiver has already exited. The run claims it by token.
pub struct Grant {
    pub width: f64,
    release: Option<(Admit, AdmitAsk)>,
}
impl Grant {
    pub fn submitted(mut self) {
        self.release = None;
    }
}
impl Drop for Grant {
    fn drop(&mut self) {
        if let Some((admit, ask)) = self.release.take() {
            let _ = admit(&ask);
        }
    }
}
const POLL: Duration = Duration::from_millis(10);
pub fn remote_admission(
    admit: Admit,
    ask: AdmitAsk,
    wait: &AdmissionWait,
) -> Result<Option<Grant>> {
    if ask.want < 1. || wait.cancelled() {
        return Ok(None);
    }
    let (tx, rx) = mpsc::sync_channel(0);
    let signals = wait.clone();
    thread::Builder::new()
        .name("remote-admission".into())
        .spawn(move || {
            // A late sender owns the grant until the caller accepts it. Losing
            // the receiver on exit returns that grant to the very same token.
            let _ = tx.send(ask_until_granted(admit, ask, &signals));
        })?;
    loop {
        match rx.recv_timeout(POLL) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("admission worker stopped".into());
            }
            _ if wait.exiting() => return Ok(None),
            _ => {}
        }
    }
}

fn ask_until_granted(admit: Admit, ask: AdmitAsk, wait: &AdmissionWait) -> Result<Option<Grant>> {
    while !wait.cancelled() {
        let answer = admit(&ask)?;
        if let Some(failed) = answer.failed {
            (wait.log)(&format!(
                "its machine's capacity pool failed ({failed}); the run goes without a grant"
            ));
        }
        if answer.grant > 0. {
            let grant = Grant {
                width: answer.grant,
                release: Some((
                    admit,
                    AdmitAsk {
                        token: ask.token,
                        ..Default::default()
                    },
                )),
            };
            return Ok((!wait.cancelled()).then_some(grant));
        }
        if let Some(text) = answer.refusal {
            (wait.log)(&format!("on its machine, {text}"));
        }
        let start = Instant::now();
        while !wait.cancelled() && start.elapsed() < wait.every {
            thread::sleep(POLL.min(wait.every.saturating_sub(start.elapsed())));
        }
    }
    Ok(None)
}
