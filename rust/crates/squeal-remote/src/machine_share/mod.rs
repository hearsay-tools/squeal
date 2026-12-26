//! One lifecycle owner per worktree/pool. Its mailbox serializes provider calls, not
//! host traffic: lanes read snapshots and the lease renews independently of a slow wake.
mod acquire;
mod disk;
mod exit;
mod git;
mod loss;
mod options;
mod owner;
mod sleep;
mod wake;
use crate::{
    connect::{Error, Result},
    disk_recheck::ReplacementBudget,
    exec_host::{MachineShare, Reached},
    lease::{
        Claimant, HEARTBEAT_MS, KeepCap, Liveness, MachineGroup, MachineKey, Release,
        recorded_daemon_liveness,
        share::{self, CarriedSlot, EXIT_EVICT_MS, ShareEvent, ShareLease},
    },
    presence::machine_scope,
    provider::{
        MachineCapabilities, MachineRecord, MachineResult, RemoteMachine, RemoteMachineProvider,
        SshTarget,
    },
    providers::provider_of,
    prune::registry_path,
    registry::Registry,
    settings::RemoteLane,
};
pub use git::GitLease;
pub use options::*;
use owner::Owner;
pub use sleep::{
    LaneRegistration, ListingRetry, ListingScope, SharedLane, SleepOutcome, exec_busy_text,
};
use squeal_json::JsString;
use squeal_worktree::WorktreeEnv;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, Weak,
        atomic::{AtomicBool, AtomicI64, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime},
};
pub(crate) use wake::backoff_ms;

pub fn held_slot_index(slot: Option<&dyn CarriedSlot>) -> Option<usize> {
    let id = slot?.held()?;
    let (_, index) = id.rsplit_once(":")?;
    index
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| index.parse().ok())
        .flatten()
}

const ENDING: &str = "the daemon's exit released the remote machine";
struct Shared {
    current: Mutex<Option<Machine>>,
    slept: Mutex<Option<u64>>,
    last: AtomicI64,
    // None from sleep until a real request reaches the machine again.
    retries: Mutex<Option<usize>>,
    wake: Mutex<wake::Wake>,
    exit: Arc<AtomicBool>,
    removing: AtomicBool,
    tokens: Mutex<Vec<JsString>>,
    lanes: Mutex<Vec<Weak<sleep::Joined>>>,
    git: Arc<git::Gate>,
    loss: Mutex<sleep::Loss>,
}

type Job = Box<dyn FnOnce(&mut Owner<'_>) + Send>;
enum Message {
    Run(Job),
    Event(ShareEvent),
    Exit,
}
type Flight = OnceLock<Result<Machine>>;
pub struct SharedMachine {
    shared: Arc<Shared>,
    now: Clock,
    send: mpsc::Sender<Message>,
    worker: Mutex<Option<JoinHandle<()>>>,
    serial: Mutex<()>,
    reaching: Mutex<Weak<Flight>>,
}

pub fn share_machine(options: ShareOptions) -> Result<Arc<SharedMachine>> {
    let kind = &options.lane.provider;
    let provider = provider_of(kind).ok_or_else(|| format!("no remote provider \"{kind}\""))?;
    SharedMachine::start(options, provider)
}

impl SharedMachine {
    pub fn start(
        options: ShareOptions,
        provider: &'static dyn RemoteMachineProvider,
    ) -> Result<Arc<Self>> {
        if provider.traits().kind != options.lane.provider {
            return Err("provider does not match lane".into());
        }
        let now = options.now.clone();
        let shared = Arc::new(Shared {
            current: Mutex::default(),
            slept: Mutex::default(),
            last: AtomicI64::new(now()),
            retries: Mutex::new(Some(0)),
            wake: Mutex::default(),
            exit: Arc::default(),
            removing: AtomicBool::new(false),
            tokens: Mutex::default(),
            lanes: Mutex::default(),
            git: Arc::default(),
            loss: Mutex::default(),
        });
        let (send, recv) = mpsc::channel();
        let control = shared.clone();
        let events = send.clone();
        let worker = thread::Builder::new()
            .name("machine-share".into())
            .spawn(move || owner::run(Arc::new(options), provider, control, events, recv))?;
        Ok(Arc::new(Self {
            shared,
            now,
            send,
            worker: Mutex::new(Some(worker)),
            serial: Mutex::new(()),
            reaching: Mutex::default(),
        }))
    }
    fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Owner<'_>) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (tx, rx) = mpsc::channel();
        self.send
            .send(Message::Run(Box::new(move |m| {
                let _ = tx.send(work(m));
            })))
            .map_err(|_| ENDING)?;
        rx.recv().map_err(|_| ENDING)?
    }
    pub fn current(&self) -> Option<Machine> {
        self.shared.current.lock().unwrap().clone()
    }
    pub(crate) fn wake_failed(&self) -> bool {
        self.shared.wake.lock().unwrap().failed
    }
    /// A lost lease also closes the lanes and clears `awake`. Only the
    /// provider's successful sleep preserves a listed machine's evidence.
    pub fn slept(&self, incarnation: u64) -> bool {
        !self.ending() && *self.shared.slept.lock().unwrap() == Some(incarnation)
    }
    pub fn awake(&self) -> bool {
        self.shared
            .current
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|m| m.awake)
    }
    pub fn activity(&self) {
        self.shared.last.store((self.now)(), Ordering::Release);
        if self.shared.loss.lock().unwrap().pending() {
            let _ = self.send.send(Message::Run(Box::new(|o| o.retry_loss())));
        }
    }
    pub fn lost(&self) -> Result<()> {
        self.call(|o| {
            o.lost();
            Ok(())
        })
    }
    pub fn ending(&self) -> bool {
        self.shared.exit.load(Ordering::Acquire)
    }
    pub fn exit_signal(&self) -> Arc<AtomicBool> {
        self.shared.exit.clone()
    }
    pub fn begin_exit(&self) {
        self.shared.exit.store(true, Ordering::Release);
        self.shared.git.notify();
    }
    pub fn release(&self) -> Result<()> {
        self.begin_exit();
        let mut worker = self.worker.lock().unwrap();
        if let Some(handle) = worker.take() {
            let _guard = self.serial.lock().unwrap();
            let _ = self.send.send(Message::Exit);
            handle
                .join()
                .map_err(|_| "remote machine lifecycle failed")?;
        }
        Ok(())
    }
    pub fn serial_work<T>(
        &self,
        cancel: Option<&AtomicBool>,
        work: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let _guard = self.serial()?;
        if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            return Err("its lane closed".into());
        }
        work()
    }
    /// Concurrent callers observe the same failed attempt too, not a series of acquires.
    pub fn reach_machine(&self) -> Result<Machine> {
        self.join_reach(false, false)
    }
    pub(crate) fn connect_machine(&self, retry: bool) -> Result<Machine> {
        let result = self.join_reach(retry, true);
        if !retry {
            self.await_connection();
        }
        result
    }
    fn join_reach(&self, retry: bool, by_lane: bool) -> Result<Machine> {
        if self.ending() {
            return Err(ENDING.into());
        }
        let flight = {
            let mut active = self.reaching.lock().unwrap();
            active
                .upgrade()
                .filter(|f| f.get().is_none())
                .unwrap_or_else(|| {
                    let f = Arc::new(Flight::new());
                    *active = Arc::downgrade(&f);
                    f
                })
        };
        let result = flight.get_or_init(|| self.call(move |o| o.reach(retry, by_lane)));
        if self.ending() {
            return Err(ENDING.into());
        }
        result.clone()
    }
}
impl Drop for SharedMachine {
    fn drop(&mut self) {
        self.begin_exit();
        let _ = self.send.send(Message::Exit);
    }
}
impl MachineShare for SharedMachine {
    fn reach(&self) -> Result<Reached> {
        self.renew_wakes();
        let m = self.reach_machine()?;
        Ok(Reached {
            machine_id: m.id.into(),
            ssh: m.ssh,
            places: m.places,
            has_git_repository: m.capabilities.has_git_repository,
        })
    }
    fn refresh_git(&self) -> Result<()> {
        self.refresh_git_with(None)
    }
    fn serial(&self) -> Result<MutexGuard<'_, ()>> {
        let guard = self.serial.lock().unwrap();
        if self.ending() {
            return Err(ENDING.into());
        }
        Ok(guard)
    }
    fn exec_busy(&self, token: &JsString) {
        let mut tokens = self.shared.tokens.lock().unwrap();
        if !tokens.contains(token) {
            tokens.push(token.clone())
        }
        self.shared.last.store((self.now)(), Ordering::Release);
    }
    fn exec_idle(&self, token: &JsString) {
        let mut tokens = self.shared.tokens.lock().unwrap();
        if let Some(i) = tokens.iter().position(|t| t == token) {
            tokens.remove(i);
            drop(tokens);
            self.activity()
        }
    }
    fn exec_tokens(&self) -> Vec<JsString> {
        self.shared.tokens.lock().unwrap().clone()
    }
}
