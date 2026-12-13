//! The live hook boundary. Resolve a consumer once under lifecycle exclusion;
//! thereafter a driver owns the exact turn, never a lookup recipe.
pub(super) mod drive;
mod expiry;
mod fence;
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
    pub settings: Settings,
    pub book: Book,
    route: Route,
    started: i64,
    changes: AtomicU64,
}
impl Engine {
    pub(super) fn new(service: &Service, settings: Settings, handle: Handle, started: i64) -> Self {
        let route = Route {
            server: service.server.clone(),
            root: settings.root.to_str().expect("validated root").into(),
            registration: handle.incarnation().into(),
        };
        let book = Book::from_handles(route.clone(), service.writers.clone());
        Self {
            handle,
            settings,
            route,
            book,
            started,
            changes: AtomicU64::new(0),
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
    // Only under Owner exclusion, for a verified current consumer and harness.
    fn bind(&self, pin: &consumers::Pin, harness: Harness) -> Result<receipts::Pin> {
        self.live()?;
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
            .or_else(|_| self.book.enroll(who))
            .map_err(refusal)
    }
}

/// The fields and methods used only by the next driver row are intentional.
#[allow(dead_code)]
pub(crate) struct Live<'a> {
    pub scratch: &'a Scratch,
    pub settings: &'a Settings,
    pub handle: &'a Handle,
    pub env: &'a WorktreeEnv,
    pub owner: &'a Owner,
    pub fence: LiveFence<'a>,
    pub book: &'a Book,
    pub key: Key,
    pub pins: Option<Pins>,
    pub deadline: Instant,
}
#[allow(dead_code)]
impl Live<'_> {
    pub fn presence(&self) -> Result<Presence> {
        self.recheck()?;
        self.fence
            .engine
            .unwrap()
            .presence(self.fence.service, now()?)
    }
    pub fn recheck(&self) -> Result<()> {
        self.fence.check(self.deadline)?;
        if let Some((c, p)) = &self.pins {
            if c.key() != &self.key || p.identity().action != *c.generation() {
                return Err(Refusal::Conflict);
            }
            self.book.current(p).map_err(refusal)?;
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
            let known = writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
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
            let pins = match known {
                Some((h, c))
                    if h == hook.harness && requested.is_none_or(|g| g == c.generation()) =>
                {
                    let p = engine.bind(&c, h)?;
                    Some((c, p))
                }
                None if requested.is_none() && matches!(hook.action, Action::Prepare(_)) => None,
                _ => return Err(Refusal::Conflict),
            };
            Ok((pins, engine.changes.load(Ordering::Acquire)))
        })?;
        let env =
            hook_registration::environment(&self.scratch, &engine.settings, engine.handle.temp())?;
        let fence = LiveFence::driver(self, &engine, &key, hook.harness, pins.as_ref(), changes);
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
