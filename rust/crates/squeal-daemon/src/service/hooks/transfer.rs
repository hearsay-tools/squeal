//! One per Ready incarnation. Open and Finish run on different calls; neither
//! holds a receipt, lifecycle reservation or writer across the exchange.
mod dispatch;
#[cfg(test)]
mod tests;

use super::observations::Reservation;
use super::{
    Call, EventFence, Refusal, Result, Settings, now, refusal, registry, unavailable, writer,
};
use crate::{
    consumers::{Slot, TurnStamp},
    context::External,
    hook_registration, hook_view,
    observer_data::{Original, clock::read_clock, progress::Authenticated},
    observer_proof::{Challenges, Echo, Nonce, Opening, Window},
    observer_time::Evidence,
    settlement, stop_facts,
};
use squeal_hooks::{Action, Hook};
use squeal_keys::volatile::VtPattern;
use squeal_store::StoreKind;
use std::time::Instant;

pub(in crate::service) struct Transfers(Challenges<(Retained, Reservation)>);

type Finished = (Retained, Authenticated, Instant);

/// No history token exists yet. A peer can yield to the first engine on this
/// server. An engine, once selected, can never yield to another registration.
pub(in crate::service) struct Retained {
    pub settings: Settings,
    pub hook: Hook,
    pub turn: TurnStamp,
    pub engine: Option<String>,
    pub original: Original,
    server: String,
    clock: Evidence,
    by: Instant,
}

impl Transfers {
    pub fn new(server: &str) -> Option<Self> {
        Challenges::new(server).map(Self)
    }

    /// The transport has already charged transit to ctx.deadline. Only a
    /// committed Main burn can supply the second commitment. Never retry a
    /// failure here: it can follow a successful burn, even before insertion.
    fn open(
        &self,
        ctx: &mut Call<'_>,
        hook: &Hook,
        clock: &[u8],
        a: [u8; 32],
        opening: Opening,
        reservation: Reservation,
    ) -> Result<Echo> {
        let start = Instant::now();
        let (server, engine) = selection(ctx)?;
        if !self.0.matches_server(server) {
            return Err(Refusal::Conflict);
        }
        let clock = read_clock(clock).ok_or(Refusal::Invalid)?;
        let local = clock.resume(clock.origin_ns).map_err(unavailable)?;
        let window = Window::new(
            start,
            reservation.deadline().min(ctx.deadline).min(local.deadline),
        )
        .ok_or(Refusal::Unavailable)?;
        let by = window.deadline();
        let server = server.to_owned();
        let engine = engine.map(str::to_owned);
        let (state, commitment) = ctx.owner.exclusive(by, || {
            let (turn, original, ext) = observe(ctx, hook, clock, by)?;
            let guard = ctx.history.as_ref().map(|_| ctx.main_guard()).transpose()?;
            let sample = original.sample().ok_or(Refusal::Unavailable)?;
            let (_, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
            ctx.recheck()?;
            // 192 also checks this durable turn, harness and actual wait in
            // the burn transaction. No filesystem policy probes inside SQL.
            #[cfg(test)]
            let cut = tests::cuts::CUT.take();
            let (next, commitment) = ctx
                .book
                .consume_observer(pin, &turn, sample, a, by, move |tx| {
                    #[cfg(test)]
                    let _until_ack = &cut;
                    match &guard {
                        Some(g) => g.revalidate(tx),
                        None => Ok(true),
                    }
                })
                .map_err(|e| match e {
                    settlement::Error::Busy => Refusal::Busy,
                    settlement::Error::Stale => Refusal::Conflict,
                    settlement::Error::RolledBack => Refusal::Failed,
                    _ => Refusal::Unavailable,
                })?;
            ctx.advance(next)?;
            hook_view::check_policy(ctx.env.root(), ext.policy()).map_err(unavailable)?;
            let state = Retained {
                settings: ctx.settings.clone(),
                hook: hook.clone(),
                turn,
                engine,
                original,
                server,
                clock,
                by,
            };
            Ok((state, commitment))
        })?;
        ctx.recheck()?;
        self.0
            .retain(
                state.original.binding(),
                opening,
                commitment,
                window,
                (state, reservation),
            )
            .ok_or(Refusal::Unavailable)
    }

    /// Cancellation before Finish competes for the same nonce. Once taken,
    /// the fresh Slow admission owns the remaining cancellation checks.
    fn cancel(&self, nonce: Nonce) -> bool {
        self.0.cancel(nonce)
    }

    /// Call even on malformed material with a recognizable nonce. No lookup
    /// of the owner or decoding of P until the challenge has been spent.
    fn redeem(
        &self,
        server: &str,
        nonce: Nonce,
        material: Option<([u8; 32], &[u8])>,
    ) -> Result<(Reservation, Finished)> {
        let Some((secret, bytes)) = material else {
            self.cancel(nonce);
            return Err(Refusal::Invalid);
        };
        let ((state, reservation), proof) = self
            .0
            .redeem(server, nonce, &secret, bytes)
            .ok_or(Refusal::Conflict)?;
        let authenticated = state
            .original
            .authenticate(proof)
            .ok_or(Refusal::Conflict)?;
        let by = state.by;
        Ok((reservation, (state, authenticated, by)))
    }
}

impl Retained {
    /// Inside a fresh Call on these settings and hook, by the earlier of the
    /// finish frame and challenge deadlines. Still restore using same-view
    /// handoff, policy, wait and *local* receipt turn before Slow admission.
    pub fn check(&self, ctx: &Call<'_>) -> Result<()> {
        let (server, engine) = selection(ctx)?;
        if server != self.server
            || ctx.settings != &self.settings
            || self.engine.as_deref().is_some_and(|id| Some(id) != engine)
        {
            return Err(Refusal::Conflict);
        }
        let by = self.by.min(ctx.deadline);
        ctx.owner.exclusive(by, || {
            let (turn, current, _) = observe(ctx, &self.hook, self.clock, by)?;
            if turn != self.turn || current.binding() != self.original.binding() {
                return Err(Refusal::Conflict);
            }
            Ok(())
        })
    }
}

fn selection<'a>(ctx: &'a Call<'_>) -> Result<(&'a str, Option<&'a str>)> {
    let EventFence::Service(f) = &ctx.fence else {
        return Err(Refusal::Invalid);
    };
    ctx.recheck()?;
    let engine = if ctx.history.is_some() {
        None
    } else {
        Some(ctx.engine()?.incarnation())
    };
    Ok((&f.service.server, engine))
}

// Under lifecycle exclusion, after resolving this requester's local pins.
fn observe(
    ctx: &Call<'_>,
    hook: &Hook,
    clock: Evidence,
    by: Instant,
) -> Result<(TurnStamp, Original, External)> {
    let Action::Prepare(p) = &hook.action else {
        return Err(Refusal::Invalid);
    };
    let (consumer, pin) = ctx.pins.as_ref().ok_or(Refusal::NotRegistered)?;
    if pin.identity().harness != hook.harness {
        return Err(Refusal::Conflict);
    }
    let ext = External::acquire(
        ctx.scratch,
        ctx.env,
        now()?,
        p.process.as_ref(),
        ctx.presence()?,
        VtPattern::Node24_21,
        by,
    )
    .map_err(unavailable)?;
    let sides = hook_registration::sides(ext.policy())?;
    let policy = stop_facts::Policy::read(ctx.env, &ext, &sides).map_err(|_| Refusal::Failed)?;
    policy
        .begin_slow(hook.harness, clock.started_ms, pin.turn())
        .map_err(|_| Refusal::Failed)?
        .ok_or(Refusal::Conflict)?;
    let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        if consumer.harness(tx)? != hook.harness
            || !consumer.read(tx, Slot::StopWait)?.waits(hook.harness)
        {
            return Ok(None);
        }
        consumer.turn_stamp(tx).map(Some)
    })
    .map_err(unavailable)?
    .ok_or(Refusal::Conflict)?;
    let original = Original::new(
        ctx.scratch.clone_id(),
        ctx.settings,
        hook,
        ext.policy(),
        &turn,
        clock,
    )
    .ok_or(Refusal::Invalid)?;
    hook_view::check_policy(ctx.env.root(), ext.policy()).map_err(unavailable)?;
    ctx.recheck()?;
    ctx.book.quiescent(pin).map_err(refusal)?;
    registry::check(by)?;
    Ok((turn, original, ext))
}
