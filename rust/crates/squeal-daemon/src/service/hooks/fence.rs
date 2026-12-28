//! A transition reservation, not a held lock. Owner serializes durable
//! reads and binds; the registry excludes engine transitions through seeding.
use super::{private::PrivateFence, *};
use crate::{
    lifecycle::{Fence, Scope, UNANSWERED},
    waiter_lock,
};

pub(crate) struct LiveFence<'a> {
    pub(super) service: &'a Service,
    pub(super) engine: Option<&'a Engine>,
    pub(super) history: Option<&'a Binding>,
    harness: Harness,
    driver: Option<Key>,
    pub(super) expected: Option<receipts::Pin>,
    pub(super) bound: Option<Pins>,
    changes: u64,
    reserved: bool,
    revoked: bool,
    pub(super) background: bool,
}
impl Drop for LiveFence<'_> {
    fn drop(&mut self) {
        self.release();
    }
}
impl<'a> LiveFence<'a> {
    pub(super) fn new(service: &'a Service, engine: Option<&'a Engine>, harness: Harness) -> Self {
        Self {
            service,
            engine,
            history: None,
            harness,
            driver: None,
            expected: None,
            bound: None,
            changes: 0,
            reserved: false,
            revoked: false,
            background: false,
        }
    }
    pub(super) fn active(service: &'a Service, source: &'a Active, harness: Harness) -> Self {
        let mut fence = Self::new(service, None, harness);
        match source {
            Active::Engine(e) => fence.engine = Some(e),
            Active::History(h) => fence.history = Some(h),
        }
        fence
    }
    fn binding(&self) -> Option<&Binding> {
        self.engine.map(|e| &e.binding).or(self.history)
    }
    pub(super) fn driver(
        service: &'a Service,
        source: &'a Active,
        key: &Key,
        harness: Harness,
        pins: Option<&Pins>,
        changes: u64,
    ) -> Self {
        let mut fence = Self::active(service, source, harness);
        fence.driver = Some(key.clone());
        fence.expected = pins.map(|(_, p)| p.clone());
        fence.changes = changes;
        fence
    }
    pub(super) fn reserve(&mut self, end: Instant) -> Result<()> {
        if !self.reserved {
            self.service.registry.lock().unwrap().begin_change(end)?;
            self.reserved = true;
        }
        Ok(())
    }
    pub(super) fn reserve_expiry(&mut self, end: Instant) -> Result<()> {
        self.service.registry.lock().unwrap().begin_expiry(end)?;
        self.reserved = true;
        Ok(())
    }
    fn release(&mut self) {
        if self.reserved {
            let mut r = self.service.registry.lock().unwrap();
            // A lost accepted ticket closes Owner, including pre-engine writes.
            // Keep the reservation until shutdown closes every receipt gate.
            if self.service.lifecycle.closed() {
                r.fail();
            }
            r.release_change();
            self.reserved = false;
            self.revoked = false;
        }
    }
    pub(super) fn check(&self, end: Instant) -> Result<()> {
        let mut r = self.service.registry.lock().unwrap();
        if let Some(e) = self.engine {
            let active = if self.background {
                r.background(&e.settings.root, &e.route.registration, end)?
            } else {
                r.active(&e.settings.root, &e.route.registration, end)?
            };
            if !std::ptr::eq(e, active.as_ref()) {
                return Err(Refusal::Conflict);
            }
            e.live()
        } else if let Some(h) = self.history {
            r.check_history(h, end)
        } else {
            r.accepting(end)
        }
    }
    pub(super) fn absence_epoch(&self) -> u64 {
        self.changes
    }
    /// The opening behind this driver's transition wrote nothing. Let go of
    /// the transition and stand on the epoch that it made itself, so that the
    /// driver can try again. Not if anything else moved the epoch.
    fn unopened(&mut self) -> Result<()> {
        if !self.revoked {
            return Ok(());
        }
        if self.driver.is_none() || self.expected.is_some() || self.bound.is_some() {
            return Err(Refusal::Conflict);
        }
        self.changes += 1;
        self.check_absent()?;
        self.release();
        Ok(())
    }
    pub(super) fn check_absent(&self) -> Result<()> {
        if let (Some(e), Some(key)) = (self.binding(), &self.driver)
            && e.changes.now(key) != self.changes
        {
            return Err(Refusal::Conflict);
        }
        Ok(())
    }
}
impl Fence for LiveFence<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, end: Instant) -> Result<()> {
        self.reserve(end)?;
        self.check(end)?;
        if let Some(key) = &self.driver {
            if !matches!(&scope, Scope::One(k) if *k == key) {
                return Err(Refusal::Conflict);
            }
            if self.expected.is_none() {
                self.check_absent()?;
            }
        }
        let bindings = self.service.registry.lock().unwrap().bindings();
        let mut drain = vec![];
        for binding in bindings {
            let (session, agent) = match scope {
                Scope::Session(s) => (s, None),
                Scope::One(key) => {
                    let c = key.identity();
                    if c.worktree_id != binding.book.worktree() {
                        continue;
                    }
                    (c.session_id.as_str(), Some(c.agent_id.as_str()))
                }
            };
            let revoked = binding
                .book
                .revoke_matching(session, agent, self.expected.as_ref())
                .map_err(refusal)?;
            binding.changes.advance(session);
            if revoked {
                drain.push(binding);
            }
        }
        // A deadline can abandon the operation, never the fence: each book
        // keeps its own and admits nobody before it is reached. So visit every
        // book, also after one missed the deadline.
        let mut missed = None;
        for e in drain {
            if e.book.drain_until(end).is_err() {
                missed.get_or_insert(e);
            }
        }
        if let Some(e) = missed {
            if self.service.writers.iter().any(writer::Writer::stuck) {
                self.service.scratch.log(e.book.worktree(), UNANSWERED);
                self.service.registry.lock().unwrap().fail();
            }
            return Err(Refusal::Unavailable);
        }
        self.check(end)?;
        self.revoked = true;
        Ok(())
    }
    fn bind(&mut self, pin: &consumers::Pin) -> Result<()> {
        // InTurn's raced keep is not the driver's own missing registration.
        if self.driver.is_some() && !self.revoked {
            return Err(Refusal::Conflict);
        }
        if let Some(e) = self.engine {
            e.live()?;
        }
        if let Some(binding) = self.binding() {
            let p = binding.bind(pin, self.harness)?;
            self.bound = Some((pin.clone(), p));
        }
        if self.driver.is_some() {
            self.release();
        }
        Ok(())
    }
    fn departed(&mut self, pins: &[consumers::Pin]) -> Result<()> {
        waiter_lock::departed(&self.service.scratch, pins)?;
        if let (Some(e), Some(key)) = (self.binding(), &self.driver) {
            self.changes = e.changes.now(key);
            self.expected = None;
            self.release();
        }
        // The last turn of the worktree may have ended with them. The owner
        // looks again by itself when this does not reach it.
        if let Some(pin) = pins.first() {
            let worktree = &pin.key().identity().worktree_id;
            for active in self.service.registry.lock().unwrap().bindings() {
                if let Active::Engine(e) = active
                    && e.binding.book.worktree() == worktree
                {
                    e.handle.look_again();
                }
            }
        }
        Ok(())
    }
}

pub(crate) enum EventFence<'a> {
    Service(LiveFence<'a>),
    Private(PrivateFence<'a>),
}

impl EventFence<'_> {
    pub(super) fn check(&self, end: Instant) -> Result<()> {
        match self {
            Self::Service(f) => f.check(end),
            Self::Private(f) => f.check(end),
        }
    }
    pub(super) fn check_absent(&self) -> Result<()> {
        match self {
            Self::Service(f) => f.check_absent(),
            Self::Private(f) => f.check_absent(),
        }
    }
    pub(super) fn unopened(&mut self) -> Result<()> {
        match self {
            Self::Service(f) => f.unopened(),
            // Its one transition is spent.
            Self::Private(_) => Err(Refusal::Conflict),
        }
    }
    pub(super) fn take_bound(&mut self) -> Option<Pins> {
        match self {
            Self::Service(f) => f.bound.take(),
            Self::Private(f) => f.bound.take(),
        }
    }
    pub(super) fn expect_pin(&mut self, p: receipts::Pin) {
        match self {
            Self::Service(f) => f.expected = Some(p),
            Self::Private(f) => f.expected = Some(p),
        }
    }
}
impl Fence for EventFence<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, end: Instant) -> Result<()> {
        match self {
            Self::Service(f) => f.revoke_and_drain(scope, end),
            Self::Private(f) => f.revoke_and_drain(scope, end),
        }
    }
    fn bind(&mut self, pin: &consumers::Pin) -> Result<()> {
        match self {
            Self::Service(f) => f.bind(pin),
            Self::Private(f) => f.bind(pin),
        }
    }
    fn departed(&mut self, pins: &[consumers::Pin]) -> Result<()> {
        match self {
            Self::Service(f) => f.departed(pins),
            Self::Private(f) => f.departed(pins),
        }
    }
}
