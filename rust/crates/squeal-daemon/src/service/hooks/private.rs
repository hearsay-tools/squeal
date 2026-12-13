//! One childless operation under the private book's exclusive clone lifetime.
use super::*;
use crate::{
    consumers::TurnStamp,
    lifecycle::{Fence, Scope},
    receipts::Private,
    waiter_lock,
};
use rustix::fs::{Access, access};

impl Private<Continuation> {
    /// Call once on a freshly opened private owner. Supply the trusted literal
    /// settings and an already validated native Prepare. The pair handler owns
    /// one-operation sequencing, prior comparisons beyond TurnStamp and the
    /// ban on Pending. Encode inside the callback. On return close, or suspend
    /// this exact book for a terminal vote. Never poll, run Git or wait for output.
    pub fn with_call<T>(
        &mut self,
        settings: &Settings,
        hook: &Hook,
        stamp: Option<&TurnStamp>,
        driver: impl FnOnce(&mut Call<'_>) -> Result<T>,
    ) -> Result<T> {
        let (scratch, end) = self.scope();
        registry::check(end)?;
        if settings.root.to_str() != Some(&self.route().root) {
            return Err(Refusal::Conflict);
        }
        let key = history::validate(settings, hook)?;
        if !matches!(hook.action, Action::Prepare(_) | Action::PrepareKept(_))
            || !settings.env.contains_key(std::ffi::OsStr::new("PATH"))
            || !settings.bundle.is_file()
            || access(&settings.bundle, Access::READ_OK).is_err()
            || [&settings.git, &settings.node]
                .iter()
                .any(|p| !p.is_file() || access(*p, Access::EXEC_OK).is_err())
        {
            return Err(Refusal::Invalid);
        }
        hook_registration::before_engine(scratch, settings, |env| {
            let presence =
                hook_presence::History::private(scratch, &settings.root, self.guard(), now()?, end)
                    .map_err(unavailable)?;
            let pins = self.owner().exclusive(end, || {
                history::bind(scratch, self.book(), self.route(), &key, hook, stamp, end)
            })?;
            let fence = PrivateFence {
                private: self,
                key: key.clone(),
                harness: hook.harness,
                expected: pins.as_ref().map(|(_, p)| p.clone()),
                bound: None,
                revoked: false,
            };
            let mut ctx = Call {
                scratch,
                settings,
                history: Some(presence),
                env,
                owner: self.owner(),
                fence: EventFence::Private(fence),
                book: self.book(),
                key,
                pins,
                deadline: end,
            };
            ctx.recheck()?;
            let result = driver(&mut ctx)?;
            ctx.recheck()?;
            Ok(result)
        })
    }
}

pub(crate) struct PrivateFence<'a> {
    private: &'a Private<Continuation>,
    key: Key,
    harness: Harness,
    pub(super) expected: Option<receipts::Pin>,
    pub(super) bound: Option<Pins>,
    revoked: bool,
}

impl PrivateFence<'_> {
    pub(super) fn check(&self, end: Instant) -> Result<()> {
        if self.private.owner().closed() {
            return Err(Refusal::Unavailable);
        }
        registry::check(end.min(self.private.scope().1))
    }
    pub(super) fn check_absent(&self) -> Result<()> {
        if self.expected.is_some() || self.revoked || self.bound.is_some() {
            return Err(Refusal::Conflict);
        }
        let (scratch, _) = self.private.scope();
        if writer::snapshot(scratch, StoreKind::Main, |tx| self.key.resolve(tx))
            .map_err(unavailable)?
            .is_some()
        {
            return Err(Refusal::Conflict);
        }
        Ok(())
    }
}

impl Fence for PrivateFence<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, end: Instant) -> Result<()> {
        self.check(end)?;
        if !matches!(scope, Scope::One(key) if key == &self.key) || self.revoked {
            return Err(Refusal::Conflict);
        }
        if self.expected.is_none() {
            self.check_absent()?;
        }
        let id = self.key.identity();
        let book = self.private.book();
        let revoked = book
            .revoke_matching(&id.session_id, Some(&id.agent_id), self.expected.as_ref())
            .map_err(refusal)?;
        if revoked {
            book.drain().map_err(unavailable)?;
        }
        self.check(end)?;
        self.revoked = true;
        Ok(())
    }
    fn bind(&mut self, pin: &consumers::Pin) -> Result<()> {
        if !self.revoked || pin.key() != &self.key {
            return Err(Refusal::Conflict);
        }
        let p = resolve(
            self.private.book(),
            self.private.route(),
            pin,
            self.harness,
            true,
        )?;
        self.bound = Some((pin.clone(), p));
        self.revoked = false;
        Ok(())
    }
    fn departed(&mut self, pins: &[consumers::Pin]) -> Result<()> {
        if !self.revoked || !matches!(pins, [p] if p.key() == &self.key) {
            return Err(Refusal::Conflict);
        }
        waiter_lock::departed(self.private.scope().0, pins)?;
        self.expected = None;
        self.revoked = false;
        Ok(())
    }
}
