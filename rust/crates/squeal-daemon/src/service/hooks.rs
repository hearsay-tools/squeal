//! The live hook boundary. Resolve a consumer once under lifecycle exclusion;
//! thereafter a driver owns the exact turn, never a lookup recipe.
pub(super) mod drive;
mod expiry;
mod fence;
mod history;
pub use history::{HistoryAccess, HistoryRequest};
mod lifecycle;
use super::{Service, registry, unavailable};
use crate::{
    consumers::{self, Key},
    context::Presence,
    hook_registration,
    lifecycle::Owner,
    receipts::{self, Authority, Route},
    registration::Handle,
    scratch::Scratch,
    settlement::Held,
    socket::{Refusal, Reply, Settings},
    writer,
};
pub(super) use drive::drive;
use fence::LiveFence;
use squeal_hooks::{Action, Harness, Hook};
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::sync::Arc;
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Refusal>;
pub(crate) type Continuation = Option<drive::Parked>;
pub(crate) type Book = Authority<Held, Continuation>;
type Pins = (consumers::Pin, receipts::Pin);

pub(super) fn now() -> Result<i64> {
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
    absent: drive::Absent,
}

/// The session authority is common, but history never has an engine handle.
pub(super) struct Binding {
    pub settings: Settings,
    pub book: Book,
    route: Route,
    changes: AtomicU64,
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
            absent: drive::Absent::default(),
        }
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
    fn new(service: &Service, settings: Settings, registration: String) -> Self {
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
            changes: AtomicU64::new(0),
        }
    }
    // Only under Owner exclusion, for a verified current consumer and harness.
    fn bind(&self, pin: &consumers::Pin, harness: Harness) -> Result<receipts::Pin> {
        self.resolve(pin, harness, true)
    }
    fn resolve(
        &self,
        pin: &consumers::Pin,
        harness: Harness,
        enroll: bool,
    ) -> Result<receipts::Pin> {
        let id = pin.key().identity();
        if id.worktree_id != self.book.worktree() {
            return Err(Refusal::Conflict);
        }
        let who = Hook {
            harness,
            session: id.session_id.as_str().into(),
            agent: id.agent_id.as_str().into(),
            action: pin.generation().clone(),
        };
        self.book
            .resolve(&self.route, &who)
            .or_else(|e| {
                if enroll {
                    self.book.enroll(who)
                } else {
                    Err(e)
                }
            })
            .map_err(refusal)
    }
}

pub(crate) type Live<'a> = Call<'a, &'a Handle>;
pub type History<'a> = Call<'a, ()>;

/// The history specialization has no handle, presence or engine operations.
pub struct Call<'a, H> {
    pub scratch: &'a Scratch,
    pub settings: &'a Settings,
    pub handle: H,
    pub env: &'a WorktreeEnv,
    pub owner: &'a Owner,
    pub(crate) fence: LiveFence<'a>,
    pub(crate) book: &'a Book,
    pub key: Key,
    pub pins: Option<Pins>,
    pub deadline: Instant,
}
impl<'a> Live<'a> {
    fn engine_source(&self) -> Result<&'a Engine> {
        self.fence.engine.ok_or(Refusal::Unavailable)
    }
    pub fn engine(&self) -> Result<&'a Handle> {
        Ok(&self.engine_source()?.handle)
    }
    pub fn presence(&self) -> Result<Presence> {
        self.recheck()?;
        self.fence
            .engine
            .unwrap()
            .presence(self.fence.service, now()?)
    }
}
impl<H> Call<'_, H> {
    pub fn recheck(&self) -> Result<()> {
        self.fence.check(self.deadline)?;
        if let Some((c, p)) = &self.pins {
            if c.key() != &self.key || p.identity().action != *c.generation() {
                return Err(Refusal::Conflict);
            }
            if self.fence.history.is_some() {
                self.book.quiescent(p).map_err(refusal)?;
            } else {
                self.book.current(p).map_err(refusal)?;
            }
        } else {
            self.fence.check_absent()?;
        }
        Ok(())
    }
    /// Update the lifecycle CAS too, not only the caller's turn counter.
    pub fn advance(&mut self, p: receipts::Pin) -> Result<()> {
        let (_, turn) = self.pins.as_mut().ok_or(Refusal::Conflict)?;
        if turn.identity() != p.identity() {
            return Err(Refusal::Conflict);
        }
        *turn = p.clone();
        self.fence.expected = Some(p);
        self.recheck()
    }
    pub fn adopt(&mut self, c: consumers::Pin) -> Result<()> {
        let (bound, p) = self.fence.bound.take().ok_or(Refusal::Conflict)?;
        if bound != c || c.key() != &self.key {
            return Err(Refusal::Conflict);
        }
        self.fence.expected = Some(p.clone());
        self.pins = Some((c, p));
        self.recheck()
    }
    pub fn end_child(&mut self) -> Result<()> {
        self.recheck()?;
        let (c, p) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
        self.owner.end_child(
            &self.settings.root,
            c,
            p.identity().harness,
            now()?,
            &mut self.fence,
            self.deadline,
        )?;
        self.pins = None;
        self.recheck()
    }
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
        let engine = self.registry.lock().unwrap().active(root, id, end)?;
        engine.live()?;
        let key = Key::new(
            engine.book.worktree(),
            hook.session.as_str().ok_or(Refusal::Invalid)?,
            hook.agent.as_str().ok_or(Refusal::Invalid)?,
        )
        .map_err(|_| Refusal::Invalid)?;
        let (pins, changes) = self.lifecycle.exclusive(end, || {
            let pins = requester(&self.scratch, &key, hook, true, end)?
                .map(|c| engine.bind(&c, hook.harness).map(|p| (c, p)))
                .transpose()?;
            Ok((pins, engine.changes.load(Ordering::Acquire)))
        })?;
        let env =
            hook_registration::environment(&self.scratch, &engine.settings, engine.handle.temp())?;
        let source = Active::Engine(engine.clone());
        let fence = LiveFence::driver(self, &source, &key, hook.harness, pins.as_ref(), changes);
        let mut ctx = Live {
            scratch: &self.scratch,
            settings: &engine.settings,
            handle: &engine.handle,
            env: &env,
            owner: &self.lifecycle,
            fence,
            book: &engine.book,
            key,
            pins,
            deadline: end,
        };
        ctx.recheck()?;
        let reply = driver(&mut ctx, hook)?.encode()?;
        ctx.recheck()?;
        Ok(reply)
    }
}
