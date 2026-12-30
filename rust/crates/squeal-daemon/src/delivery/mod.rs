//! Private hook delivery. Project under a reservation, release SQL, then finish the
//! independent side reads. No mutation here, including on an accepted silent handoff.
mod registration;
mod render;
mod scope;
mod sides;
mod told;

#[cfg(feature = "daemon-allocator")]
pub(crate) use registration::saved;
pub use registration::{Admission, Budget, Debt, debt};
pub use render::status;
pub(crate) use sides::{Reads, read as sides};

use crate::{
    consumers::{Patch, Pin, Slot},
    context::{self, Delivery, Event, Existing, External, Status},
    lifecycle,
    registration::evidence::Evidence,
    scratch::Scratch,
    settlement::{Bundle, Contact, Tests},
    stop_facts::Recorded,
    surfaces::{self, Side},
    test_news,
};
use rusqlite::{Error, Result, Transaction};
use scope::Scope;
use squeal_hooks::{
    Generation, Harness, PiRegistration,
    header::{Display, Warning},
    news,
};
use squeal_json::JsString as J;
use squeal_store::repos::{Registration, TestFileRef};
use std::{collections::HashMap, io, sync::Arc};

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
    pub writing: Option<(i64, Option<i64>)>,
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
    pub(crate) status: Arc<Status>,
    scope: Scope,
    bundle: Bundle,
    debt: Debt,
    projection: Projection,
    alongside: Option<Projection>,
    since: Option<Registration>,
    loaders: Option<HashMap<String, usize>>,
    entries: bool,
    told: Option<test_news::Told>,
}
struct Projection {
    context: Delivery,
    warning: Option<(Warning, Option<Patch>)>,
}

pub struct Delta {
    pub prepared: Prepared,
    /// Revalidate only on immediate writes, never to acknowledge an old display.
    pub guard: test_news::Guard,
    pub status: Arc<Status>,
    pub forget_rest: bool,
    /// Cannot infer a clean side, pass, or quiet Stop from an unavailable read.
    pub missing: Vec<(Side, io::Error)>,
}

/// Standalone read. The driver instead supplies its already verified snapshot.
pub fn read<'a>(
    tx: &Transaction<'_>,
    req: &'a Request<'a>,
    ext: &External,
    fresh: Option<&Evidence>,
    walks: Option<&[Option<Vec<J>>]>,
    since: Option<Registration>,
) -> Result<Draft<'a>> {
    let read = test_news::read(tx, req.pin, req.at, fresh)?;
    let status = ext.status(tx, req.pin, fresh)?;
    from_read(tx, req, ext, fresh, walks, since, (read, status))
}

/// The files of the entries, and whether one of them fails.
fn report(plan: &news::Plan<'_>) -> Result<(Vec<TestFileRef>, bool)> {
    let files = plan.entries.iter().map(|e| scope::file(e.check));
    let failed = plan.entries.iter().any(|e| {
        e.state
            .is_some_and(|s| s.seen.outcome == news::Outcome::Fail)
    });
    Ok((files.collect::<Result<_>>()?, failed))
}

pub(crate) fn from_read<'a>(
    tx: &Transaction<'_>,
    req: &'a Request<'a>,
    ext: &External,
    fresh: Option<&Evidence>,
    walks: Option<&[Option<Vec<J>>]>,
    since: Option<Registration>,
    (read, mut status): (test_news::Read, Status),
) -> Result<Draft<'a>> {
    if walks.map(<[_]>::len) != fresh.map(|f| f.files.len()) {
        return Err(Error::InvalidQuery);
    }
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
    let snapshot = read.snapshot(req.roots);
    if req.at_revision.is_some_and(|n| n != snapshot.revision) {
        return Err(Error::InvalidQuery);
    }
    let scope = Scope::capture(tx, req, ext, fresh, &read)?;
    let plan = scope.plan(&snapshot);
    let entries = !plan.entries.is_empty();
    if plan.entries.is_empty() && !read.withheld().is_empty() {
        return Err(test_news::changed()); // Silence would claim that there is no news.
    }
    let (files, failed) = report(&plan)?;
    let project = |side| -> Result<Projection> {
        let report = context::Report {
            transitions: entries,
            failed,
            side,
            alone: ext.unanswered,
            files: &files,
        };
        let mut context = ext.delivery_writing(
            tx,
            pin,
            &status,
            fresh,
            req.display,
            (req.event, report),
            req.writing,
        )?;
        let warning = req
            .edited
            .then(|| {
                ext.warning(
                    tx,
                    pin,
                    &status,
                    req.existing.zip(walks),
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
    let told = told::named(req, fresh, &read, &plan)?;
    status.header.installed = plan.dependencies_installed(read.installed);
    Ok(Draft {
        status: Arc::new(status),
        request: req,
        read,
        scope,
        bundle,
        debt,
        projection,
        alongside,
        since,
        loaders: sides::loaders(req, fresh, walks)?,
        entries,
        told,
    })
}

impl Draft<'_> {
    /// Whether it names edited files that no test reads.
    pub(crate) fn hints(&self) -> bool {
        let mut both = [Some(&self.projection), self.alongside.as_ref()].into_iter();
        both.any(|p| p.is_some_and(|p| matches!(p.warning, Some((_, Some(_))))))
    }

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
        let sides = self.sides(scratch)?;
        self.complete(sides, recorded)
    }

    /// In memory only.
    pub(crate) fn complete(
        self,
        (mut code, mut lint, missing): Reads,
        recorded: Option<&Recorded>,
    ) -> io::Result<Delta> {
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
        let text = render::delta(
            req,
            (&self.status, &d, &self.scope, self.read.rest()),
            &plan,
            code,
            lint,
            shown,
            recorded,
        )
        .map_err(io::Error::other)?;
        // Beside an engine that did not answer nothing is claimed anyway.
        let partial = self.scope.unconfirmed();
        if text.is_none() && !missing.is_empty() && !partial {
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
            status: self.status,
            forget_rest: d.changes.forget_rest,
            missing,
        })
    }
}
