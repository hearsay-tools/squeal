//! Guard service effects with the same turn through projection and admission.
use super::*;
use receipts::{Pin, Reservation};
use rusqlite::Transaction;
use settlement::{Bundle, Error, Settled};
use squeal_hooks::ReportId;

pub(in crate::service) fn checked(reply: &Reply) -> Result<()> {
    reply.encode()?;
    Ok(())
}

impl From<settlement::Error> for Refusal {
    fn from(error: Error) -> Self {
        match error {
            Error::Busy => Refusal::Busy,
            Error::Stale | Error::Moved => Refusal::Conflict,
            Error::TooLarge => Refusal::TooLarge,
            Error::RolledBack => Refusal::Failed,
            // 103 keeps a lost ticket quarantined until lifecycle revocation and drain.
            Error::Expired | Error::Closed | Error::Entropy | Error::Ambiguous => {
                Refusal::Unavailable
            }
        }
    }
}

impl Live<'_> {
    pub(super) fn end_marked_child(&mut self, stamp: crate::consumers::LeaveStamp) -> Result<()> {
        self.recheck()?;
        let (c, p) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
        self.owner.end_marked_child(
            &self.settings.root,
            (c, &stamp),
            p.identity().harness,
            now()?,
            &mut self.fence,
            self.deadline,
        )?;
        self.pins = None;
        self.recheck()
    }
}

pub(in crate::service) fn committed(ctx: &mut Live<'_>, result: Settled) -> Result<()> {
    ctx.advance(result.pin)?;
    if result.end_child {
        match result.leave {
            Some(stamp) => ctx.end_marked_child(stamp)?,
            None => ctx.end_child()?, // Explicit unmarked legacy bundle only.
        }
    }
    check_sides(result.code, result.lint)
}

// Neither route may replay the committed main decision. A superseded
// side mark is a successful no-op, not a failed ticket.
pub(in crate::service) fn check_sides(
    code: Option<std::result::Result<bool, Error>>,
    lint: Option<std::result::Result<bool, Error>>,
) -> Result<()> {
    for ack in [code, lint].into_iter().flatten() {
        ack?;
    }
    Ok(())
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub(in crate::service) enum Applied {
    Done,
    /// A confirmed guarded end revision miss, never an ambiguous ticket.
    Moved,
}

fn applied(ctx: &mut Live<'_>, outcome: std::result::Result<Pin, Error>) -> Result<Applied> {
    match outcome {
        Ok(p) => {
            ctx.advance(p)?;
            Ok(Applied::Done)
        }
        Err(Error::Moved) => {
            ctx.recheck()?;
            Ok(Applied::Moved)
        }
        Err(e) => Err(e.into()),
    }
}

/// Recheck the owner before submission, then compare the SQL part of the
/// original history observation in the same Main job as the driver's proof.
/// Never attach this to an offer: a vote pays the view already handed off.
fn at_mutation(
    ctx: &Live<'_>,
    check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
) -> Result<impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static> {
    let guard = if ctx.history.is_some() {
        Some(ctx.main_guard()?)
    } else {
        ctx.recheck()?;
        None
    };
    Ok(move |tx: &Transaction<'_>| {
        if let Some(guard) = &guard
            && !guard.revalidate(tx)?
        {
            return Ok(false);
        }
        check(tx)
    })
}

/// For independent actions only. Win a checked-out poll before mutating.
pub(in crate::service) fn immediate(
    ctx: &mut Live<'_>,
    action: settlement::Action,
    check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
) -> Result<Applied> {
    let check = at_mutation(ctx, check)?;
    let (c, p) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let outcome = ctx.book.immediate(p, c, action, ctx.deadline, check);
    applied(ctx, outcome)
}

pub(super) fn report_by(ctx: &Live<'_>) -> Instant {
    ctx.deadline.min(Instant::now() + Duration::from_secs(5))
}

/// Kept for the host's output and the way of the vote to the daemon. Of 1,457
/// votes the slowest came 178 ms after it was sent, beside a busy store.
const VOTE_SENT: Duration = Duration::from_millis(200);

/// For news that a next hook can tell: a message without its vote is told
/// again, and a fix after it is not (032-569). Not for a Stop or a refusal.
/// A Stop does not wait for the vote of such news either.
pub(super) fn time_to_vote(ctx: &Live<'_>, bundle: &mut Bundle) -> Result<()> {
    if ctx.deadline.saturating_duration_since(Instant::now()) < VOTE_SENT {
        return Err(Refusal::Unavailable);
    }
    bundle.yields = true;
    Ok(())
}

pub(in crate::service) fn reserve<'a>(ctx: &Live<'a>) -> Result<Lease<'a>> {
    ctx.recheck()?;
    let lease = ctx
        .book
        .reserve(pin(ctx)?, report_by(ctx))
        .map_err(refusal)?;
    Ok(Lease::new(ctx.book, lease))
}

/// Keep cleanup armed across a fallible, consuming call to 103. A raced
/// alongside writer can refuse the transfer even after a successful read.
#[must_use]
pub(in crate::service) struct Lease<'a> {
    book: &'a Book,
    pin: Pin,
    id: ReportId,
    lease: Option<Reservation>,
    ordinary: bool,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.book.abandon_preparing(&self.pin, &self.id);
    }
}

impl<'a> Lease<'a> {
    pub(super) fn new(book: &'a Book, lease: Reservation) -> Self {
        Self {
            book,
            pin: lease.pin().clone(),
            id: lease.id().clone(),
            lease: Some(lease),
            ordinary: false,
        }
    }

    pub(in crate::service) fn abandon(self) {
        drop(self);
    }

    fn take(&mut self, ctx: &Live<'_>) -> Result<Reservation> {
        let p = pin(ctx)?;
        if !std::ptr::eq(ctx.book, self.book) || p.identity() != self.pin.identity() {
            return Err(Refusal::Conflict);
        }
        self.book.current(&self.pin).map_err(refusal)?;
        Ok(self.lease.take().expect("one consuming transfer"))
    }

    pub(in crate::service) fn immediate(
        mut self,
        ctx: &mut Live<'_>,
        action: settlement::Action,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<Applied> {
        let check = at_mutation(ctx, check)?;
        let lease = self.take(ctx)?;
        let c = &ctx.pins.as_ref().ok_or(Refusal::Conflict)?.0;
        let outcome = self
            .book
            .immediate_reserved(lease, c, action, ctx.deadline, check);
        applied(ctx, outcome)
    }

    /// Only the ordinary news and Edit peek no-vote paths, never Stop.
    pub(in crate::service) fn ordinary(mut self) -> Self {
        self.ordinary = true;
        self
    }

    pub(in crate::service) fn silent(
        mut self,
        ctx: &mut Live<'_>,
        bundle: Bundle,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
        reply: Reply,
    ) -> Result<Reply> {
        self.validate(&reply, None)?;
        let check = at_mutation(ctx, check)?;
        let lease = self.take(ctx)?;
        let result = self.book.settle_silent(
            lease,
            bundle,
            now()?,
            ctx.deadline,
            check,
            self.ordinary && ctx.history.is_none(),
        )?;
        committed(ctx, result)?;
        Ok(reply)
    }

    /// `silent` for a contact alone, without waiting for the store (032-624).
    pub(in crate::service) fn leave(
        mut self,
        ctx: &Live<'_>,
        bundle: Bundle,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
        reply: Reply,
    ) -> Result<Reply> {
        self.validate(&reply, None)?;
        let check = at_mutation(ctx, check)?;
        let lease = self.take(ctx)?;
        self.book.leave_silent(lease, bundle, now()?, check)?;
        Ok(reply)
    }

    fn validate(&self, reply: &Reply, expected: Option<&ReportId>) -> Result<()> {
        let (generation, report) = match reply {
            Reply::Answer {
                generation: Some(g),
                report,
                ..
            }
            | Reply::PiAnswer {
                generation: g,
                report,
                ..
            } => (g, report.as_ref()),
            Reply::Renewed {
                generation, report, ..
            } => (generation, Some(report)),
            _ => return Err(Refusal::Invalid),
        };
        if generation != &self.pin.identity().action || report != expected {
            return Err(Refusal::Conflict);
        }
        checked(reply)
    }

    pub(in crate::service) fn offer(
        mut self,
        ctx: &Live<'_>,
        bundle: Bundle,
        build: impl FnOnce(ReportId) -> Reply,
    ) -> Result<Reply> {
        let reply = build(self.id.clone());
        self.validate(&reply, Some(&self.id))?;
        ctx.recheck()?;
        let lease = self.take(ctx)?;
        self.book.offer(lease, bundle)?;
        Ok(reply)
    }
}

#[test]
fn settlement_refusals_preserve_moved_and_too_large() {
    // Prelude, observation RecordWait and drive effects propagate through `?`.
    fn propagate(error: Error) -> Result<()> {
        Err(error)?
    }
    assert_eq!(propagate(Error::Moved), Err(Refusal::Conflict));
    assert_eq!(propagate(Error::TooLarge), Err(Refusal::TooLarge));
}

#[test]
fn committed_sides_distinguish_rollback_from_superseded_marks() {
    assert_eq!(check_sides(Some(Ok(false)), None), Ok(()));
    assert_eq!(
        check_sides(Some(Err(Error::RolledBack)), Some(Ok(false))),
        Err(Refusal::Failed)
    );
}
