//! Private hook delivery. Project under a reservation, release SQL, then finish the
//! independent side reads. No mutation here, including on an accepted silent handoff.
mod registration;
mod render;
mod scope;
mod sides;

#[cfg(feature = "daemon-allocator")]
pub(crate) use registration::Budget;
pub use registration::{Debt, at_stop, debt, registration};
pub use render::status;

use crate::{
    consumers::{Patch, Pin, Slot},
    context::{self, Delivery, Event, Existing, External, Fresh, Status},
    lifecycle,
    scratch::Scratch,
    settlement::{Bundle, Contact, Tests},
    stop_facts::Recorded,
    surfaces::{self, Side},
    test_news::{self, Proof},
};
use rusqlite::{Error, Result, Transaction};
use scope::Scope;
use squeal_hooks::{
    Generation, Harness, PiRegistration,
    header::{Display, Warning},
    news,
};
use squeal_json::JsString as J;
use squeal_store::repos::Registration;
use std::{collections::HashMap, io};

fn invalid<T>(_: T) -> Error {
    Error::InvalidQuery
}

/// Even an empty text can require a receipt (Pi retrying a handed clear).
pub struct Prepared {
    pub text: Option<J>,
    pub bundle: Bundle,
    pub vote: bool,
    pub pi: Option<PiRegistration>,
}

pub struct Request<'a> {
    pub pin: &'a Pin,
    pub harness: Harness,
    pub handed: Option<&'a Generation>,
    pub event: Event,
    pub edited: bool,
    pub existing: Option<&'a Existing>,
    pub at: i64,
    pub at_revision: Option<i64>,
    pub display: &'a Display<'a>,
    pub roots: &'a news::TempRoots,
    pub sides: &'a lifecycle::Sides,
}

/// The independent side stores are not opened until the caller releases main.
pub struct Draft<'a> {
    request: &'a Request<'a>,
    read: test_news::Read,
    scope: Scope,
    bundle: Bundle,
    debt: Debt,
    projection: Projection,
    alongside: Option<Projection>,
    since: Option<Registration>,
    loaders: Option<HashMap<String, usize>>,
    entries: bool,
}
struct Projection {
    context: Delivery,
    warning: Option<(Warning, Option<Patch>)>,
}

pub struct Delta {
    pub prepared: Prepared,
    /// Revalidate only on immediate writes, never to acknowledge an old display.
    pub guard: test_news::Guard,
    pub status: Status,
    pub forget_rest: bool,
    /// Cannot infer a clean side, pass, or quiet Stop from an unavailable read.
    pub missing: Vec<(Side, io::Error)>,
}

/// Borrow both proofs from the same observation and transaction. `since` is
/// the adjusted codeSeenUpTo bound (including every gap), not the raw anchor.
pub fn read<'a>(
    tx: &Transaction<'_>,
    req: &'a Request<'a>,
    ext: &External,
    proof: Option<Proof<'_>>,
    fresh: Option<&Fresh<'_>>,
    since: Option<Registration>,
) -> Result<Draft<'a>> {
    from_read(tx, req, ext, proof, fresh, since, None)
}

/// The driver already has 102's verified read for this pin, instant, proof and
/// transaction. Move it into the draft after projecting any Stop facts.
pub(crate) fn from_read<'a>(
    tx: &Transaction<'_>,
    req: &'a Request<'a>,
    ext: &External,
    proof: Option<Proof<'_>>,
    fresh: Option<&Fresh<'_>>,
    since: Option<Registration>,
    paired: Option<(test_news::Read, Option<&Recorded>)>,
) -> Result<Draft<'a>> {
    let pin = req.pin;
    if req.edited && req.event != Event::Tool
        || req.at_revision.is_some() && req.event != Event::Stop
    {
        return Err(Error::InvalidQuery);
    }
    if req.edited
        && fresh.is_some()
        && req.existing.is_none()
        && ext
            .policy()
            .policy
            .get("delivery")
            .is_some_and(|p| p["uncoveredEdits"].as_bool() == Some(true))
    {
        return Err(Error::InvalidQuery);
    }
    let debt = debt(tx, pin, req.harness, req.handed)?;
    let mut bundle = match debt {
        Debt::Repeat if matches!(req.event, Event::Tool | Event::Prompt) => {
            return Err(Error::InvalidQuery);
        }
        Debt::Suppress => registration::suppressed(tx, pin, req.display)?,
        _ => {
            let mut b = Bundle::new(pin);
            b.patches
                .push(pin.read(tx, Slot::RegistrationOwed)?.guard());
            b
        }
    };
    scope::paired(proof.as_ref(), fresh)?;
    let (read, recorded) = match paired {
        Some(pair) => pair,
        None => (test_news::read(tx, pin, req.at, proof)?, None),
    };
    if recorded.is_some() && (fresh.is_some() || req.event != Event::Stop) {
        return Err(Error::InvalidQuery);
    }
    let snapshot = read.snapshot(req.roots);
    if req.at_revision.is_some_and(|n| n != snapshot.revision) {
        return Err(Error::InvalidQuery);
    }
    let scope = Scope::capture(tx, req, fresh, &read)?;
    let plan = scope.plan(&snapshot);
    let entries = !plan.entries.is_empty();
    let files = plan
        .entries
        .iter()
        .map(|e| scope::file(e.check))
        .collect::<Result<Vec<_>>>()?;
    let failed = plan.entries.iter().any(|e| {
        e.state
            .is_some_and(|s| s.seen.outcome == news::Outcome::Fail)
    });
    let project = |side| -> Result<Projection> {
        let report = context::Report {
            transitions: entries,
            failed,
            side,
            files: &files,
        };
        let mut context = match recorded {
            Some(_) => ext.recorded_stop_delivery(tx, pin, req.display, report)?,
            None => ext.delivery(tx, pin, fresh, req.display, req.event, report)?,
        };
        context.status.header.installed = plan.dependencies_installed(read.installed);
        let warning = req
            .edited
            .then(|| {
                ext.warning(
                    tx,
                    pin,
                    fresh,
                    req.existing,
                    req.display.command,
                    context.speaks,
                )
            })
            .transpose()?;
        // Even an unchanged told slot can decide what the report omits. Keep
        // that comparison, never a second write to a slot already in the plan.
        scope::guard_told(
            tx,
            req,
            &mut context,
            warning.as_ref().and_then(|(_, p)| p.as_ref()),
        )?;
        Ok(Projection { context, warning })
    };
    let projection = project(false)?;
    let speaks = projection.context.speaks;
    // Side-only news changes which counts, revision and edit marks are told.
    // Capture that alternative now, never by reopening a newer main snapshot.
    let alongside = (!speaks
        && matches!(req.event, Event::Tool | Event::Prompt | Event::Stop)
        && (req.sides.code.is_some() || req.sides.lint))
        .then(|| project(true))
        .transpose()?;
    bundle = match req.event {
        Event::Idle if entries => bundle.wake(tx)?,
        Event::Idle => bundle,
        Event::Stop => bundle.heard_at_stop(tx, speaks)?,
        _ => bundle.heard(tx, speaks)?,
    };
    Ok(Draft {
        request: req,
        read,
        scope,
        bundle,
        debt,
        projection,
        alongside,
        since,
        loaders: sides::loaders(req, fresh)?,
        entries,
    })
}

impl Draft<'_> {
    /// Call outside SQL. Missing sides never contribute a patch. An incomplete
    /// read with no other text is a miss, not a successful silent decision.
    pub fn finish(self, scratch: &Scratch) -> io::Result<Delta> {
        self.finish_with_basis(scratch, None)
    }

    /// Only hook_read can supply the recorded Stop facts paired with this draft.
    pub(crate) fn finish_with_basis(
        self,
        scratch: &Scratch,
        recorded: Option<&Recorded>,
    ) -> io::Result<Delta> {
        let (mut code, mut lint, missing) = self.sides(scratch)?;
        let req = self.request;
        let side = !code.lines.is_empty() || !lint.lines.is_empty();
        let Projection {
            context: mut d,
            warning,
        } = if side {
            self.alongside.unwrap_or(self.projection)
        } else {
            self.projection
        };
        let mut bundle = self.bundle;
        if side {
            bundle.contact = Contact::Delivered;
        }
        for patch in [code.patch.take(), lint.patch.take()].into_iter().flatten() {
            bundle = bundle.side(patch).map_err(|_| io::ErrorKind::InvalidData)?;
        }
        let mut shown = None;
        if let Some((warning, patch)) = warning {
            shown = Some(warning);
            bundle.patches.extend(patch);
        }
        // H borrows its ordered entries. Project the same immutable input, not
        // current SQL, to render them together with the admitted side tails.
        let plan = self.scope.plan(&self.read.snapshot(req.roots));
        let text =
            render::delta(req, &d, &plan, code, lint, shown, recorded).map_err(io::Error::other)?;
        if text.is_none() && !missing.is_empty() {
            return Err(io::Error::other("incomplete silent delivery"));
        }
        let patch = plan.patch;
        let tests = self.read.prepare(patch).map_err(io::Error::other)?;
        bundle.tests = Some(Tests {
            view: tests.view,
            updates: tests.updates,
            advance: tests.advance,
        });
        bundle
            .patches
            .append(if d.speaks { &mut d.held } else { &mut d.silent });
        let vote = text.is_some() || self.debt == Debt::Suppress;
        let pi = (req.harness == Harness::Pi && self.debt == Debt::Clear)
            .then_some(PiRegistration::Cleared);
        Ok(Delta {
            prepared: Prepared {
                text,
                bundle,
                vote,
                pi,
            },
            guard: tests.guard,
            status: d.status,
            forget_rest: d.changes.forget_rest,
            missing,
        })
    }
}
