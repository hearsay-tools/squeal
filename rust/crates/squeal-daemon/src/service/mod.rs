//! Clone service for an explicitly selected layout.
mod cleaner;
#[cfg(test)]
pub(crate) use cleaner::removal;
pub(crate) mod hooks;
pub use hooks::{History, HistoryAccess, HistoryRequest};
mod inputs;
mod intake;
mod output;
mod pool;
#[cfg(feature = "dev-harness")]
pub use pool::broken;
pub(crate) mod preflight;
pub(crate) mod private;
mod registry;
mod temp;
mod unbound;
use crate::{
    allocator,
    launch::ServerGuard,
    registration::{Handle, Owners},
    scratch::{Place, Scratch, Start},
    socket::{Handler, Lifecycle, Refusal, Reply, Request, Server, native::Operation},
    writer::{Writer, Writers},
};
use registry::Registry;
use squeal_json::{Value, object};
use squeal_store::StoreKind;
#[cfg(test)]
use std::fs;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicI64, AtomicUsize, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

const CONSUMER_EXPIRY: Duration = Duration::from_secs(3);
const QUIET_AFTER: Duration = Duration::from_secs(120);
/// Until it is ready the daemon waits this long for a store that another
/// process holds, as stable does (001-161). A start that gives up leaves
/// Squeal off until the next hook, and recording a large run was seen to hold
/// the lock for a minute.
const STORE_WAIT: Duration = Duration::from_secs(120);
const TICK: Duration = Duration::from_millis(25);

struct Service {
    scratch: Scratch,
    server: String,
    temp: PathBuf,
    registry: Mutex<Registry>,
    observations: unbound::Table<hooks::observations::Progress>,
    owners: Owners,
    lifecycle: crate::lifecycle::Owner,
    shared: pool::Shared,
    writers: [Writer; 3],
    controls: allocator::Controls,
    purges: AtomicI64,
    purge_failures: AtomicI64,
    /// Requests under way.
    calls: AtomicUsize,
}
impl Service {
    fn new(
        scratch: &Scratch,
        server: &str,
        temp: PathBuf,
        writers: &Writers,
        controls: allocator::Controls,
        quiet_after: Duration,
    ) -> io::Result<Self> {
        let main = writers.writer(StoreKind::Main);
        let (shared, host) = pool::Shared::open(scratch, &temp, &main)?;
        let owners = Owners::hosted(
            scratch.clone(),
            main.clone(),
            host,
            temp.clone(),
            quiet_after,
        )?;
        Ok(Self {
            scratch: scratch.clone(),
            server: server.into(),
            temp,
            registry: Mutex::default(),
            observations: unbound::Table::default(),
            owners,
            lifecycle: crate::lifecycle::Owner::new(scratch, writers, crate::context::forget)
                .reading_beside(),
            shared,
            writers: [
                main,
                writers.writer(StoreKind::Code),
                writers.writer(StoreKind::Lint),
            ],
            controls,
            purges: AtomicI64::new(0),
            purge_failures: AtomicI64::new(0),
            calls: AtomicUsize::new(0),
        })
    }

    fn writer_stats(&self) -> Value {
        let [main, code, lint] = self.writers.each_ref().map(|w| output::writer(w.stats()));
        object! {"main"=>main,"code"=>code,"lint"=>lint}
    }
    fn stats(&self) -> Value {
        self.stats_for(None)
    }
    fn stats_for(&self, using: Option<&Path>) -> Value {
        let c = self.controls;
        // Rows and pending intents from one registry snapshot (032-369).
        let ((roots, failures, cleanup), intents, full) = {
            let mut registry = self.registry.lock().unwrap();
            if let Some(root) = using {
                registry.locate(root);
            }
            (
                registry.observations(),
                registry.intent_ids(),
                registry.full(),
            )
        };
        object! {
            "server"=>&self.server,"pid"=>i64::from(std::process::id()),
            "allocator"=>object!{"dirtyDecayMs"=>c.dirty_decay_ms as i64,"backgroundThread"=>c.background_thread,
                "purges"=>self.purges.load(Relaxed),"purgeFailures"=>self.purge_failures.load(Relaxed)},
            "writers"=>self.writer_stats(),
            "capacity"=>self.shared.stats(),
            "roots"=>roots,"full"=>full,"ownerFailures"=>failures,"cleanupFailures"=>cleanup.total(),
            "cleanupFailureDetails"=>cleanup.details(),"intents"=>intents,
        }
    }
    fn purge(&self, last: &mut [u64; 3]) {
        let stats = self.writers.each_ref().map(Writer::stats);
        let counts = stats.each_ref().map(|s| s.shrinks);
        if counts != *last && stats.iter().all(|s| s.idle && s.shrinks > 0) {
            *last = counts;
            let counter = if allocator::purge().is_ok() {
                &self.purges
            } else {
                &self.purge_failures
            };
            counter.fetch_add(1, Relaxed);
        }
    }
    fn pinned(
        &self,
        root: &Path,
        id: &str,
        end: Instant,
        op: impl FnOnce(&Handle) -> Reply,
    ) -> Reply {
        let handle = self.registry.lock().unwrap().active(root, id, end)?;
        let reply = op(&handle.handle);
        // Recheck after the wait AND projection. Never redirect a request or
        // return an old snapshot as the successor's observation.
        self.registry.lock().unwrap().active(root, id, end)?;
        reply
    }
    fn dispatch(&self, req: Request, end: Instant) -> Reply {
        match crate::took::hook::Hook::of(&req) {
            Some(hook) => hook.run(&self.scratch, || self.answer(req, end)),
            None => self.answer(req, end),
        }
    }
    fn answer(&self, req: Request, end: Instant) -> Reply {
        self.registry.lock().unwrap().accepting(end)?;
        match req {
            Request::Shutdown => {
                let mut r = self.registry.lock().unwrap();
                r.accepting(end)?;
                r.stop();
                Ok(object! {})
            }
            Request::Hook {
                root,
                registration,
                hook,
            } => self.event(&root, &registration, &hook, end, hooks::drive),
            // An end waits for the start it ends, which can take as long as its
            // hook lives while another process writes to the store (032-595).
            Request::HookLifecycle { root, hook } if intake::ends(&hook) => {
                in_turn(end, || self.lifecycle(&root, None, &hook, end))
            }
            Request::HookLifecycle { root, hook } => self.lifecycle(&root, None, &hook, end),
            // 032-384 (dispatch only, agreed with 369's owner via the parent).
            Request::Bind {
                settings,
                harness,
                phase,
            } => self.bind(settings, harness, phase, end),
            Request::HistoryHook { root, epoch, hook } => {
                hooks::HistoryAccess(self).admit_js(&root, &epoch, &hook, end)
            }
            Request::PinnedOpen { root, target, hook } => {
                self.pinned_open(&root, &target, &hook, end)
            }
            Request::HookOpen {
                settings,
                hook,
                check,
            } => {
                let target = check.target();
                let engine = match target {
                    crate::lifecycle::OpenTarget::Engine(id) => Some(id),
                    crate::lifecycle::OpenTarget::Inactive { .. } => None,
                };
                // A start that is left without an engine gets one with its own
                // settings, not with those of the History it joins.
                let starts = engine.is_none() && intake::starts(&hook);
                let own = starts.then(|| settings.clone());
                // A checked Open compares a preflight pin. Losing that engine
                // here is the same conflict as losing it under the lifecycle fence.
                let settings = self
                    .hook_inputs(settings, engine, end)
                    .map_err(|e| match e {
                        Refusal::NotRegistered => Refusal::Conflict,
                        other => other,
                    })?;
                let check = Some((target, &check.prior));
                let reply = in_turn(end, || {
                    self.lifecycle_with(&settings.root, Some(&settings), &hook, check, end)
                });
                // The hook registers its worktree only after this answer. One
                // refused with time left failed for another reason than a write.
                let late = Instant::now() + intake::TO_REGISTER > end;
                let lost = match &reply {
                    Ok(_) => true,
                    Err(e) => matches!(e, Refusal::Busy | Refusal::Unavailable | Refusal::Failed),
                };
                if let Some(own) = own.filter(|_| late && lost) {
                    let _ = self.start_unattended(own);
                }
                reply
            }
            Request::Native { settings, op, hook } => {
                // Without an engine, each step joins what the root holds then,
                // and a wait keeps the caller's own settings between its polls.
                let settings = match op.engine() {
                    Some(id) => self.hook_inputs(settings, Some(id), end)?,
                    None => settings,
                };
                if matches!(op, Operation::Preflight | Operation::EnginePreflight(_)) {
                    // The registration that follows reads the same rows.
                    if let Some(root) = settings.root.to_str() {
                        let id = squeal_store::layout::worktree_id_of_real_path(root);
                        self.lifecycle.read_beside(&id);
                    }
                    // A start revokes its session in every worktree, which
                    // moves this read's mark too. Read again, but only once:
                    // different settings stay a Conflict.
                    let mut moved = false;
                    return in_turn(end, || match self.native(&settings, &op, &hook, end) {
                        Err(Refusal::Conflict) if !std::mem::replace(&mut moved, true) => {
                            Err(Refusal::Busy)
                        }
                        reply => reply,
                    });
                }
                self.native(&settings, &op, &hook, end)
            }
            Request::Remote {
                root,
                registration,
                payload,
            } => self.pinned(&root, &registration, end, |h| {
                h.remote(payload, end).map_err(unavailable)
            }),
            Request::Checkpoint {
                root,
                registration,
                query,
            } => self.pinned(&root, &registration, end, |h| {
                let mut value = h.checkpoint(query, end).map_err(unavailable)?;
                let obs = h.last().map_err(unavailable)?;
                let at = hooks::now()?;
                let heartbeat = h.looked(&obs, at);
                if at.saturating_sub(heartbeat) > 5000 * squeal_presence::HEARTBEAT_GRACE_INTERVALS
                {
                    return Err(Refusal::Unavailable);
                }
                if let Value::Object(o) = &mut value {
                    o.insert("heartbeat", heartbeat);
                }
                Ok(value)
            }),
            Request::Stats => Ok(self.stats()),
            Request::Locate(root) => Ok(self.stats_for(Some(&root))),
            Request::Differs(settings) => self.differs(settings),
            // The desk answers these itself, only while Starting.
            Request::Intend { .. } | Request::Abandon => Err(Refusal::Invalid),
            Request::Resume { settings } => self.resume(settings, end),
            Request::Register { settings, replace } => in_turn(end, || {
                self.register(settings.clone(), replace.clone(), end)
            }),
            Request::Unregister { root, registration } => {
                self.unregister(&root, &registration, end)
            }
            Request::Status {
                root,
                registration,
                files,
            } => self.pinned(&root, &registration, end, |h| {
                let mut value = output::snapshot(
                    &registration,
                    false,
                    h.projected_status(files, end).map_err(unavailable)?,
                )?;
                let (trace, pids) = h.telemetry();
                if let Value::Object(o) = &mut value {
                    o.insert("trace", trace);
                    o.insert("hostPids", pids);
                }
                Ok(value)
            }),
            Request::Refresh {
                root,
                registration,
                files,
                rest,
            } => self.pinned(&root, &registration, end, |h| {
                if rest && let Some(reply) = at_rest(h, end) {
                    return output::snapshot(&registration, true, reply);
                }
                let reply = h.projected_refresh(files, end).map_err(unavailable)?;
                // Not ready: every runner failed to list (003-52).
                output::snapshot(&registration, reply.observation.ready, reply)
            }),
            Request::Look {
                root,
                registration,
                names,
                waits,
            } => self.pinned(&root, &registration, end, |h| {
                if let Some(reply) = at_rest(h, end) {
                    return output::snapshot(&registration, true, reply);
                }
                let reply = h.look_at(names, waits, end).map_err(unavailable)?;
                output::snapshot(&registration, reply.observation.ready, reply)
            }),
            Request::Last {
                root,
                registration,
                names,
            } => self.pinned(&root, &registration, end, |h| {
                let reply = h.last_look(names, end).map_err(unavailable)?;
                output::snapshot(&registration, reply.observation.ready, reply)
            }),
            Request::Explicit {
                root,
                registration,
                action,
            } => self.pinned(&root, &registration, end, |h| {
                if let crate::socket::Explicit::Page {
                    revision,
                    offset,
                    rest,
                } = action
                {
                    let page = h.page(revision, offset, rest, end).map_err(unavailable)?;
                    let withdrawals = page
                        .detail
                        .as_ref()
                        .and_then(|d| d.as_ref().ok())
                        .map(|d| d.withdrawals as i64);
                    let mut reply = output::snapshot(&registration, false, page)?;
                    if let Value::Object(o) = &mut reply {
                        o.insert("withdrawals", withdrawals);
                    }
                    return Ok(reply);
                }
                let mut reply = h.explicit(action, end).map_err(unavailable)?;
                if let Value::Object(o) = &mut reply {
                    o.insert("registration", &registration);
                }
                Ok(reply)
            }),
            Request::Run {
                root,
                registration,
                files,
                promote_ms,
            } => self.pinned(&root, &registration, end, |h| {
                h.request(files, promote_ms, end).map_err(unavailable)?;
                Ok(object! {"registration"=>&registration})
            }),
        }
    }
}
/// At rest a look asks first whether the disk is as it was. What that refuses
/// is listed again, in the same call.
fn at_rest(
    h: &crate::registration::Handle,
    end: Instant,
) -> Option<crate::registration::projection::Projected> {
    let rests = h.last().is_ok_and(|o| o.quiet && !o.missed);
    rests.then(|| h.rest(end).ok()).flatten()
}
/// A start waits for another worktree's start or change instead of failing
/// (032-546). Only for calls whose Busy means that nothing was reserved or
/// written, or whose own prior check refuses a second write. Within the
/// caller's deadline; a stopping clone answers Unavailable at the next try.
/// Past the deadline, that is a sleep that took too long: still Busy.
fn in_turn<T>(end: Instant, mut op: impl FnMut() -> Result<T, Refusal>) -> Result<T, Refusal> {
    const AGAIN: Duration = Duration::from_millis(5);
    let mut waited = false;
    loop {
        match op() {
            Err(Refusal::Busy) if Instant::now() + AGAIN < end => {
                #[cfg(test)]
                if let Some(waiting) = crate::lifecycle::PIN_WAIT.take() {
                    waiting.send(()).unwrap();
                }
                thread::sleep(AGAIN);
            }
            Err(Refusal::Unavailable) if waited && Instant::now() >= end => {
                return Err(Refusal::Busy);
            }
            reply => return reply,
        }
        waited = true;
    }
}
fn unavailable(e: io::Error) -> Refusal {
    match e.kind() {
        io::ErrorKind::WouldBlock => Refusal::Busy,
        io::ErrorKind::InvalidInput => Refusal::Invalid,
        _ => Refusal::Unavailable,
    }
}

struct Call<'a>(&'a AtomicUsize);
impl<'a> Call<'a> {
    fn new(calls: &'a AtomicUsize) -> Self {
        calls.fetch_add(1, Relaxed);
        Self(calls)
    }
}
impl Drop for Call<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

#[derive(Default)]
struct Desk(OnceLock<Service>, OnceLock<bool>);
impl Handler for Desk {
    fn handle(&self, req: Request, end: Instant) -> Reply {
        let service = self.0.get().ok_or(Refusal::Unavailable)?;
        let shutdown = matches!(req, Request::Shutdown);
        let reply = {
            let _call = Call::new(&service.calls);
            service.dispatch(req, end)?
        };
        if !shutdown {
            return Ok(reply);
        }
        // The supervisor joins the writers before closing (and joining) the desk.
        while self.1.get().is_none() {
            registry::check(end)?;
            thread::sleep(Duration::from_millis(2));
        }
        if self.1.get() != Some(&true) {
            return Err(Refusal::Failed);
        }
        Ok(object! {"drained"=>true,"writers"=>service.writer_stats()})
    }
    fn hold(
        &self,
        root: &Path,
        id: &str,
        wait: &squeal_hooks::WaitId,
        line: std::os::unix::net::UnixStream,
    ) {
        if let Some(service) = self.0.get() {
            service.hold(root, id, wait, line);
        }
    }
}

/// Dedicated foreground or launch child. Acquire exactly one lifetime guard.
/// Return only after draining all producers, the socket and the three writers.
pub fn serve(anchor: &Path, inherited: bool) -> io::Result<()> {
    serve_with_quiet_after(anchor, inherited, QUIET_AFTER)
}

/// Private driver override for short retirement tests. A worktree's explicit
/// host idle policy still takes precedence over this default.
pub fn serve_with_quiet_after(
    anchor: &Path,
    inherited: bool,
    quiet_after: Duration,
) -> io::Result<()> {
    serve_layout(
        Scratch::open(anchor)?,
        anchor,
        inherited,
        quiet_after,
        None,
        &|_| {},
    )
}

/// The detached entry has no worktree environment. A foreground daemon may
/// supply its first registration, using the same validation as the socket.
pub fn serve_live(
    anchor: &Path,
    inherited: bool,
    initial: Option<crate::socket::Settings>,
) -> io::Result<()> {
    let scratch = if inherited {
        Scratch::open_live(anchor)?
    } else {
        Scratch::ensure_live(anchor)?
    };
    serve_layout(scratch, anchor, inherited, QUIET_AFTER, initial, &|_| {})
}

/// Test fixture only (feature `dev-harness`, never the shipping CLI): a
/// foreground live daemon in the caller's process whose startup holds after
/// bind, before the writers, until `after_bind` returns (032 D16 tests).
#[cfg(feature = "dev-harness")]
pub fn serve_live_held(
    anchor: &Path,
    runtime: Option<PathBuf>,
    after_bind: &dyn Fn(),
) -> io::Result<()> {
    let scratch = Scratch::open_live_in(anchor, runtime)?;
    serve_layout(scratch, anchor, false, QUIET_AFTER, None, &|phase| {
        if matches!(phase, Phase::Bound) {
            after_bind()
        }
    })
}

/// Test fixture: hold the first SQLite open or the one-time reset.
#[cfg(feature = "dev-harness")]
pub fn serve_live_upgrading(
    opening: bool,
    anchor: &Path,
    runtime: Option<PathBuf>,
    hold: &dyn Fn(),
) -> io::Result<()> {
    let scratch = Scratch::open_live_in(anchor, runtime)?;
    serve_layout(scratch, anchor, false, QUIET_AFTER, None, &|phase| {
        if matches!(
            (phase, opening),
            (Phase::Opening, true) | (Phase::Preparing, false)
        ) {
            hold()
        }
    })
}

enum Phase {
    Bound,
    Opening,
    Preparing,
}

fn serve_layout(
    scratch: Scratch,
    anchor: &Path,
    inherited: bool,
    quiet_after: Duration,
    initial: Option<crate::socket::Settings>,
    at: &dyn Fn(Phase),
) -> io::Result<()> {
    let _panics = crate::panics::watch(&scratch);
    let guard = if inherited {
        ServerGuard::inherit(&scratch)?
    } else {
        ServerGuard::acquire(&scratch)?
    };
    let executable = squeal_presence::host::program()?;
    if !crate::launch::selected(&executable) {
        return Err(io::Error::other(
            "this Squeal installation is no longer selected",
        ));
    }
    let mut scratch = scratch;
    let damage = Arc::new(std::sync::atomic::AtomicBool::new(false));
    if scratch.is_live() {
        scratch.damaged = Some(damage.clone());
    }
    let controls = allocator::controls().map_err(|_| io::Error::other("allocator controls"))?;
    if controls.dirty_decay_ms != 1000 || controls.background_thread != cfg!(target_os = "linux") {
        return Err(io::Error::other("allocator settings"));
    }
    let desk = Arc::new(Desk::default());
    let mut server = Server::bind(&scratch, guard.lifetime_file(), desk.clone())?;
    at(Phase::Bound);
    // Even the read-only damage probe can replay a crash WAL. SessionStart
    // only sends an intent if still Starting near its deadline (032-1188).
    server.preparing(true);
    at(Phase::Opening);
    if scratch.is_live() && crate::writer::recovery::suspect(&scratch)? {
        // Never carry the socket or its intents across a change of store
        // identity. Keep the same lifetime lock through recovery and rebind.
        if server.lifecycle() != Lifecycle::Starting || server.finished() {
            return server.close();
        }
        server.close()?;
        scratch = crate::writer::recovery::recover(&scratch, anchor, &guard)?;
        scratch.damaged = Some(damage.clone());
        server = Server::bind(&scratch, guard.lifetime_file(), desk.clone())?;
        server.preparing(true);
    }
    let mut start = Start::new(&scratch, None);
    let temp = temp::prepare(&scratch, anchor)?;
    start.done("its lock, socket and folders");
    let end = Instant::now() + STORE_WAIT;
    let starting = || server.lifecycle() == Lifecycle::Starting && !server.finished();
    let writers = match Writers::open_while(&scratch, || starting() && Instant::now() < end) {
        // Stopped while it waited.
        Err(_) if !starting() => {
            server.close()?;
            return temp::remove(&temp);
        }
        opened => opened?,
    };
    crate::results::upgrade::before_ready(
        &scratch,
        &writers.writer(StoreKind::Main),
        inherited,
        || {
            at(Phase::Preparing);
        },
    )?;
    server.preparing(false);
    start.done("opening the stores");
    let service = Service::new(
        &scratch,
        server.incarnation(),
        temp,
        &writers,
        controls,
        quiet_after,
    )?;
    start.done("the shared host pool");
    let service = desk.0.get_or_init(|| service);
    if let Some(settings) = initial {
        service
            .register(settings, None, Instant::now() + Duration::from_secs(30))
            .map_err(|why| io::Error::other(format!("initial registration: {why:?}")))?;
    }
    // Ready is never delayed: intents taken at the flip start afterwards.
    // Taken and published as stop evidence under one registry lock (032-369).
    let intents = intake::spawn(&desk, service.take_intents(|| server.ready_taking()))?;
    start.whole("until it answered, in all");
    let cleaner = cleaner::spawn(&desk)
        .inspect_err(|e| eprintln!("cleaner: {e}"))
        .ok();
    let mut last = [0; 3];
    let mut expiry = Instant::now() + CONSUMER_EXPIRY;
    let mut away = false;
    loop {
        if server.finished()
            || server.lifecycle() == Lifecycle::Stopping
            || damage.load(std::sync::atomic::Ordering::Relaxed)
        {
            service.registry.lock().unwrap().stop()
        }
        service.tick(Instant::now());
        if service.gives_way() {
            break;
        }
        if Instant::now() >= expiry {
            let gone = scratch.place() != Place::Here
                || server.deleted()
                || scratch.moved()
                || service.registry.lock().unwrap().lost_temp();
            if stays_away(&mut away, gone) || !crate::launch::selected(&executable) {
                service.registry.lock().unwrap().stop();
                break;
            }
            let end = Instant::now() + Duration::from_secs(5);
            let result = hooks::now().and_then(|at| service.expire_consumers(at, end));
            service.registry.lock().unwrap().record_expiry(result);
            expiry = Instant::now() + CONSUMER_EXPIRY;
        }
        service.purge(&mut last);
        thread::sleep(TICK);
    }
    server.stopping();
    service.lifecycle.read_no_more();
    let began = service.registry.lock().unwrap().stopped_at;
    let began = began.unwrap_or_else(Instant::now);
    let mut stop = Start::stopping(&scratch, None, began);
    stop.done("until it saw the request");
    while !service.registry.lock().unwrap().drained() {
        thread::sleep(TICK);
        service.tick(Instant::now());
    }
    stop.done("ending its worktrees");
    // Stopping refuses its Register; join before the writers close.
    if let Some(intents) = intents {
        let _ = intents.join();
        while !service.registry.lock().unwrap().drained() {
            thread::sleep(TICK);
            service.tick(Instant::now());
        }
    }
    stop.done("ending the starts under way");
    if let Some(cleaner) = cleaner {
        let _ = cleaner.join();
    }
    stop.done("ending the clean-up of old records");
    let pool = service.shared.close();
    stop.done("giving back its test slots");
    let closed = writers.close();
    stop.done("closing its stores");
    stop.whole("in all, until it answered");
    let _ = desk
        .1
        .set(closed.is_ok() && !service.registry.lock().unwrap().failed);
    let socket = server.close();
    if service.registry.lock().unwrap().failed {
        return Err(io::Error::other("quarantined registration"));
    }
    socket.and(closed).and(pool)?;
    temp::remove(&service.temp)
}

/// Whether the clone (032-589), or the daemon's socket or a temporary folder of
/// its runs (032-713), is gone at two looks in a row, or clients look for the
/// socket in another place. One look can fall into a
/// rename away and back.
fn stays_away(away: &mut bool, gone: bool) -> bool {
    std::mem::replace(away, gone) && gone
}

#[cfg(test)]
#[test]
fn a_clone_that_comes_back_between_two_looks_keeps_its_daemon() {
    use Place::*;
    let mut away = false;
    let ends = [Missing, Here, Another, Here, Missing, Missing, Another]
        .map(|now| stays_away(&mut away, now != Here));
    assert_eq!(ends, [false, false, false, false, false, true, true]);
}

/// Test fixture only (feature `dev-harness`, never the shipping CLI): the
/// inherited scratch daemon of `squeal-dev`, holding after bind, before the
/// writers, until `after_bind` returns (032-455).
#[cfg(feature = "dev-harness")]
pub fn serve_inherited_held(anchor: &Path, after_bind: &dyn Fn()) -> io::Result<()> {
    serve_layout(
        Scratch::open(anchor)?,
        anchor,
        true,
        QUIET_AFTER,
        None,
        &|phase| {
            if matches!(phase, Phase::Bound) {
                after_bind()
            }
        },
    )
}

#[cfg(test)]
#[path = "../../tests/service/faults.rs"]
mod faults;
