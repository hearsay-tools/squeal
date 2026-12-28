//! The live hook boundary. Resolve a consumer once under lifecycle exclusion;
//! thereafter a driver owns the exact turn, never a lookup recipe.
mod bind;
mod call;
pub use call::Call;
pub(crate) type Live<'a> = Call<'a>;
pub(super) mod drive;
mod expiry;
mod fence;
pub(super) mod history;
mod js;
pub(in crate::service) mod peer_fast;
mod prelude;
mod private;
mod recovery;
pub use history::{History, HistoryAccess, HistoryRequest};
mod lifecycle;
mod native;
pub(in crate::service) mod observations;
pub(in crate::service) mod peer_idle;
use super::{Service, registry, unavailable};
use crate::{
    consumers::{self, Key},
    context::Presence,
    hook_presence, hook_registration,
    lifecycle::Owner,
    receipts::{self, Authority, Route},
    registration::Handle,
    scratch::Scratch,
    settlement::Held,
    socket::{Refusal, Reply, Settings},
    writer,
};
pub(super) use drive::drive;
use fence::{EventFence, LiveFence};
use squeal_hooks::{Action, Event, Harness, Hook};
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::sync::{Arc, Mutex};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Refusal>;
pub(crate) type Continuation = Option<drive::Parked>;
pub(crate) type Book = Authority<Held, Continuation>;
type Pins = (consumers::Pin, receipts::Pin);

pub(super) fn now() -> Result<i64> {
    #[cfg(test)]
    if let Some(at) = super::faults::peer_clock::wall() {
        return Ok(at);
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| d.as_millis().try_into().ok())
        .ok_or(Refusal::Failed)
}
fn refusal(error: receipts::Error) -> Refusal {
    match error {
        receipts::Error::Busy => Refusal::Busy,
        receipts::Error::Stale => Refusal::Conflict,
        _ => Refusal::Unavailable,
    }
}

pub(super) struct Engine {
    pub handle: Handle,
    started: i64,
    binding: Binding,
    absent: super::unbound::Table<Box<drive::Parked>, super::unbound::First>,
}

/// The session authority is common, but history never has an engine handle.
pub(super) struct Binding {
    stops: [Mutex<()>; SESSIONS],
    pub settings: Settings,
    pub book: Book,
    route: Route,
    pub(in crate::service) changes: Epochs,
}

/// Counts the transitions of each session, so that one session's opening is no
/// change of another (032-895). Two that share a counter only refuse too much.
pub(in crate::service) struct Epochs([AtomicU64; SESSIONS]);
const SESSIONS: usize = 256;
fn place(session: &str) -> usize {
    let mut hash = DefaultHasher::new();
    session.hash(&mut hash);
    hash.finish() as usize % SESSIONS
}
impl Epochs {
    fn of(&self, session: &str) -> &AtomicU64 {
        &self.0[place(session)]
    }
    pub fn now(&self, key: &Key) -> u64 {
        self.of(&key.identity().session_id).load(Ordering::Acquire)
    }
    pub fn advance(&self, session: &str) {
        self.of(session).fetch_add(1, Ordering::Release);
    }
}
impl std::ops::Deref for Engine {
    type Target = Binding;
    fn deref(&self) -> &Binding {
        &self.binding
    }
}

pub(super) enum Active {
    Engine(Arc<Engine>),
    History(Arc<Binding>),
}
impl std::ops::Deref for Active {
    type Target = Binding;
    fn deref(&self) -> &Binding {
        match self {
            Self::Engine(e) => e,
            Self::History(h) => h,
        }
    }
}

impl Engine {
    pub(super) fn new(service: &Service, settings: Settings, handle: Handle, started: i64) -> Self {
        let binding = Binding::new(service, settings, handle.incarnation().into());
        Self {
            handle,
            started,
            binding,
            absent: Default::default(),
        }
    }
    pub(super) fn answering(&self) -> bool {
        self.book.owed() || self.book.waiting() || self.absent.waiting()
    }
    pub(super) fn stop(&self) {
        self.book.retire();
        self.handle.stop();
    }
    fn live(&self) -> Result<()> {
        match self.handle.last() {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            Err(e) => Err(unavailable(e)),
        }
    }
    fn bind(&self, pin: &consumers::Pin, harness: Harness) -> Result<receipts::Pin> {
        self.live()?;
        self.binding.bind(pin, harness)
    }
}

impl Binding {
    pub(super) fn new(service: &Service, settings: Settings, registration: String) -> Self {
        let route = Route {
            server: service.server.clone(),
            root: settings.root.to_str().expect("validated root").into(),
            registration,
        };
        let book = Book::from_handles(route.clone(), service.writers.clone());
        Self {
            settings,
            route,
            book,
            stops: [const { Mutex::new(()) }; SESSIONS],
            changes: Epochs([const { AtomicU64::new(0) }; SESSIONS]),
        }
    }
    /// For the Stop halves and votes of one session while no engine runs. Two
    /// sessions that share a place only wait for each other.
    fn stop_turn(&self, key: &Key) -> &Mutex<()> {
        &self.stops[place(&key.identity().session_id)]
    }
    // Only under Owner exclusion, for a verified current consumer and harness.
    fn bind(&self, pin: &consumers::Pin, harness: Harness) -> Result<receipts::Pin> {
        resolve(&self.book, &self.route, pin, harness, true)
    }
}

fn identity(
    book: &Book,
    pin: &consumers::Pin,
    harness: Harness,
) -> Result<Hook<squeal_hooks::Generation>> {
    let id = pin.key().identity();
    if id.worktree_id != book.worktree() {
        return Err(Refusal::Conflict);
    }
    Ok(Hook {
        harness,
        session: id.session_id.as_str().into(),
        agent: id.agent_id.as_str().into(),
        action: pin.generation().clone(),
    })
}

fn resolve(
    book: &Book,
    route: &Route,
    pin: &consumers::Pin,
    harness: Harness,
    enroll: bool,
) -> Result<receipts::Pin> {
    let who = identity(book, pin, harness)?;
    book.resolve(route, &who)
        .or_else(|e| if enroll { book.enroll(who) } else { Err(e) })
        .map_err(refusal)
}

/// A Stop. No later hook of the turn can tell what it leaves out.
fn tells_last(hook: &Hook) -> bool {
    let (Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p)) = &hook.action
    else {
        return false;
    };
    matches!(
        p.event,
        Event::Stop { guarded: false, .. }
            | Event::StopSlow { guarded: false }
            | Event::SubagentStop { .. }
            | Event::Settle
    )
}

/// Resolve the requester, never the token owner. Both admission paths call
/// this under lifecycle exclusion. Besides unpaired Prepare, only the live
/// engine can receive controls for a wait on an absent registration.
fn requester(
    scratch: &Scratch,
    key: &Key,
    hook: &Hook,
    absent_controls: bool,
    end: Instant,
) -> Result<Option<consumers::Pin>> {
    let known = writer::snapshot(scratch, StoreKind::Main, |tx| {
        let Some(c) = key.resolve(tx)? else {
            return Ok(None);
        };
        Ok(Some((c.harness(tx)?, c)))
    })
    .map_err(|_| Refusal::Failed)?;
    let requested = match &hook.action {
        Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p) => {
            p.generation.as_ref()
        }
        _ => None,
    };
    registry::check(end)?;
    match known {
        Some((h, c)) if h == hook.harness && requested.is_none_or(|g| g == c.generation()) => {
            Ok(Some(c))
        }
        None if requested.is_none() && matches!(hook.action, Action::Prepare(_)) => Ok(None),
        None if absent_controls && matches!(hook.action, Action::Poll(_) | Action::Cancel(_)) => {
            Ok(None)
        }
        _ => Err(Refusal::Conflict),
    }
}

impl Service {
    pub(super) fn event(
        &self,
        root: &Path,
        id: &str,
        hook: &Hook,
        end: Instant,
        driver: impl FnOnce(&mut Live<'_>, &Hook) -> Result<squeal_hooks::Reply>,
    ) -> Reply {
        self.event_encoded(root, id, None, hook, end, |ctx| {
            driver(ctx, hook)?.encode().map_err(Into::into)
        })
    }

    // Both tags resolve once. Encode the entire response, including any
    // native route, before releasing the driver fence.
    fn event_encoded(
        &self,
        root: &Path,
        id: &str,
        supplied: Option<&Settings>,
        hook: &Hook,
        end: Instant,
        driver: impl FnOnce(&mut Live<'_>) -> Reply,
    ) -> Reply {
        // Until the receipt resolves, pin a poll without renewing the grace.
        let engine = if matches!(hook.action, Action::Poll(_)) {
            self.registry.lock().unwrap().background(root, id, end)?
        } else {
            self.registry.lock().unwrap().active(root, id, end)?
        };
        self.engine_event(engine, supplied, hook, end, driver)
    }

    fn engine_event(
        &self,
        engine: Arc<Engine>,
        supplied: Option<&Settings>,
        hook: &Hook,
        end: Instant,
        driver: impl FnOnce(&mut Live<'_>) -> Reply,
    ) -> Reply {
        self.drive_engine(engine, supplied, hook, None, end, driver)
    }

    fn drive_engine(
        &self,
        engine: Arc<Engine>,
        supplied: Option<&Settings>,
        hook: &Hook,
        prior: Option<&crate::socket::native::Prior>,
        end: Instant,
        driver: impl FnOnce(&mut Live<'_>) -> Reply,
    ) -> Reply {
        if let Some(settings) = supplied {
            if settings != &engine.settings {
                return Err(Refusal::Conflict);
            }
            self.validate(settings)?;
        }
        engine.live()?;
        let key = Key::new(
            engine.book.worktree(),
            hook.session.as_str().ok_or(Refusal::Invalid)?,
            hook.agent.as_str().ok_or(Refusal::Invalid)?,
        )
        .map_err(|_| Refusal::Invalid)?;
        let mut found = self.live_pins(&engine, &key, hook, prior, end)?;
        if tells_last(hook)
            && let Some((_, pin)) = &found.0
            && engine.book.withdraw_vote(pin)
        {
            found = self.live_pins(&engine, &key, hook, prior, end)?;
        }
        let (pins, changes) = found;
        let env =
            hook_registration::environment(&self.scratch, &engine.settings, engine.handle.temp())?;
        let source = Active::Engine(engine.clone());
        let mut fence =
            LiveFence::driver(self, &source, &key, hook.harness, pins.as_ref(), changes);
        if let (Action::Poll(id), Some((_, pin))) = (&hook.action, &pins) {
            fence.background = engine.book.stamped(pin, id);
        }
        let mut ctx = Live {
            scratch: &self.scratch,
            settings: &engine.settings,
            history: None,
            env: &env,
            owner: &self.lifecycle,
            fence: EventFence::Service(fence),
            book: &engine.book,
            key,
            pins,
            deadline: end,
        };
        ctx.recheck()?;
        let reply = driver(&mut ctx)?;
        ctx.recheck()?;
        Ok(reply)
    }
}
