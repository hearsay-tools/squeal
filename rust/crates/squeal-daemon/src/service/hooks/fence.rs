//! A transition reservation, not a held lock. Owner serializes durable
//! reads and binds; the registry excludes engine transitions through seeding.
use super::*;
use crate::{
    lifecycle::{Fence, Scope},
    waiter_lock,
};

pub(crate) struct LiveFence<'a> {
    pub(super) service: &'a Service,
    pub(super) engine: Option<&'a Engine>,
    harness: Harness,
    driver: Option<Key>,
    pub(super) expected: Option<receipts::Pin>,
    pub(super) bound: Option<Pins>,
    changes: u64,
    reserved: bool,
    revoked: bool,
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
            harness,
            driver: None,
            expected: None,
            bound: None,
            changes: 0,
            reserved: false,
            revoked: false,
        }
    }
    pub(super) fn driver(
        service: &'a Service,
        engine: &'a Engine,
        key: &Key,
        harness: Harness,
        pins: Option<&Pins>,
        changes: u64,
    ) -> Self {
        let mut fence = Self::new(service, Some(engine), harness);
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
    fn release(&mut self) {
        if self.reserved {
            let mut r = self.service.registry.lock().unwrap();
            // A lost accepted ticket closes Owner, including pre-engine writes.
            // Keep the reservation until shutdown closes every receipt gate.
            if self.service.lifecycle.closed() {
                r.fail();
            }
            r.changing = false;
            self.reserved = false;
            self.revoked = false;
        }
    }
    pub(super) fn check(&self, end: Instant) -> Result<()> {
        let mut r = self.service.registry.lock().unwrap();
        if let Some(e) = self.engine {
            let active = r.active(&e.settings.root, &e.route.registration, end)?;
            if !std::ptr::eq(e, active.as_ref()) {
                return Err(Refusal::Conflict);
            }
            e.live()
        } else {
            r.accepting(end)
        }
    }
    pub(super) fn check_absent(&self) -> Result<()> {
        if self
            .engine
            .is_some_and(|e| e.changes.load(Ordering::Acquire) != self.changes)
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
        let engines = self.service.registry.lock().unwrap().engines();
        let mut drain = vec![];
        for engine in engines {
            let (session, agent) = match scope {
                Scope::Session(s) => (s, None),
                Scope::One(key) => {
                    let c = key.identity();
                    if c.worktree_id != engine.book.worktree() {
                        continue;
                    }
                    (c.session_id.as_str(), Some(c.agent_id.as_str()))
                }
            };
            let revoked = engine
                .book
                .revoke_matching(session, agent, self.expected.as_ref())
                .map_err(refusal)?;
            engine.changes.fetch_add(1, Ordering::Release);
            if revoked {
                drain.push(engine);
            }
        }
        // A deadline can abandon the operation, never the fence. Otherwise
        // a future lookup might restore a slot ahead of its old side writes.
        for e in drain {
            if e.book.drain().is_err() {
                self.service.registry.lock().unwrap().fail();
                return Err(Refusal::Unavailable);
            }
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
            let p = e.bind(pin, self.harness)?;
            self.bound = Some((pin.clone(), p));
        }
        if self.driver.is_some() {
            self.release();
        }
        Ok(())
    }
    fn departed(&mut self, pins: &[consumers::Pin]) -> Result<()> {
        waiter_lock::departed(&self.service.scratch, pins)?;
        if let Some(e) = self.engine
            && self.driver.is_some()
        {
            self.changes = e.changes.load(Ordering::Acquire);
            self.expected = None;
            self.release();
        }
        Ok(())
    }
}
