use super::{Prepared, invalid};
use crate::{
    consumers::{Pin, Slot},
    context, lifecycle,
    settlement::Bundle,
};
use rusqlite::{Error, Result, Transaction};
use squeal_hooks::{
    Generation, Harness, PiRegistration,
    header::{self, Display},
};
use squeal_json::JsString as J;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Debt {
    Clear,
    Repeat,
    Suppress,
}

/// Later prompt/tool only. Repeat requires a lifecycle CAS and a *new* pin.
pub fn debt(
    tx: &Transaction<'_>,
    pin: &Pin,
    harness: Harness,
    handed: Option<&Generation>,
) -> Result<Debt> {
    if let Some(g) = handed
        && (harness != Harness::Pi || g != pin.generation())
    {
        return Err(Error::InvalidQuery);
    }
    let prior = pin.read(tx, Slot::RegistrationOwed)?;
    match (prior.stored(), prior.primer(), handed) {
        (None, _, _) => Ok(Debt::Clear),
        (_, Some(_), None) => Ok(Debt::Repeat),
        (_, Some(_), Some(_)) => Ok(Debt::Suppress),
        _ => Err(Error::InvalidQuery),
    }
}

fn lines(tx: &Transaction<'_>, pin: &Pin, display: &Display<'_>) -> Result<lifecycle::Lines> {
    lifecycle::lines(
        tx,
        pin,
        display.command.as_str().ok_or(Error::InvalidQuery)?,
    )
}

fn visible(lines: &lifecycle::Lines) -> (Option<J>, Option<J>) {
    // These are exclusive prefixes of 89's progress-only registration forms.
    let code = lines
        .code
        .as_deref()
        .filter(|s| !s.starts_with("Complexity: counting"));
    let lint = lines
        .lint
        .as_deref()
        .filter(|s| !s.starts_with("Lint: linting"));
    (code.map(J::from), lint.map(J::from))
}

fn clear(tx: &Transaction<'_>, pin: &Pin) -> Result<()> {
    context::forget(tx, pin)?;
    lifecycle::forget_lines(tx, pin)
}

/// Paired prepare, including the new pin following a repeat. Missing debt or
/// either missing record is a miss, never an empty registration or a newer read.
pub fn registration(
    tx: &Transaction<'_>,
    pin: &Pin,
    harness: Harness,
    display: &Display<'_>,
) -> Result<Prepared> {
    let owed = context::owed(tx, pin)?.ok_or(Error::QueryReturnedNoRows)?;
    owed.present(
        pin,
        harness,
        display,
        &lines(tx, pin, display)?,
        None,
        Budget::Shared(header::MESSAGE_CAP),
    )
}

// Keep a deterministic room refusal distinct from invalid evidence. Only
// the opening Main job handles this marker, by rolling back its savepoint.
fn render_error(error: header::RenderError) -> Error {
    match error {
        header::RenderError::Incomplete => lifecycle::Lines::refused_answer(),
        other => invalid(other),
    }
}

impl context::Registration {
    /// Both owed presentation and a debtless first Stop use the original
    /// visible lines. Only confirmation of this seed can promote its scope.
    pub(crate) fn render_visible_complete(
        &self,
        display: &Display<'_>,
        sides: &lifecycle::Lines,
        confirmed: Option<context::Confirmed<'_>>,
        max: usize,
    ) -> Result<J> {
        let (code, lint) = visible(sides);
        self.render_seed(display, code.as_ref(), lint.as_ref(), confirmed, max, false)
    }

    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn render_first_stop(
        &self,
        display: &Display<'_>,
        sides: &lifecycle::Lines,
        confirmed: Option<context::Confirmed<'_>>,
        room: usize,
    ) -> Result<J> {
        let (code, lint) = visible(sides);
        self.render_seed(display, code.as_ref(), lint.as_ref(), confirmed, room, true)
    }

    /// Pure rendering for an original registration. Supply only visible, same-seed lines.
    pub fn render_recorded_complete(
        &self,
        display: &Display<'_>,
        code: Option<&J>,
        lint: Option<&J>,
        max: usize,
    ) -> Result<J> {
        self.render_seed(display, code, lint, None, max, false)
    }

    fn render_seed(
        &self,
        display: &Display<'_>,
        code: Option<&J>,
        lint: Option<&J>,
        confirmed: Option<context::Confirmed<'_>>,
        room: usize,
        first_stop: bool,
    ) -> Result<J> {
        // An unlisted startup without results or tiers makes no match claim.
        // Preserve the original startup advice and its exact cap budget.
        let empty = !self.header.listed
            && self.known.is_empty()
            && self.header.tiers.slow_tier.is_none()
            && self
                .header
                .tiers
                .group_tiers
                .as_ref()
                .is_none_or(Vec::is_empty);
        let worktree = &J::from(self.worktree());
        let ignored_config = &self.ignored_config(display.command);
        let now = self.at() as f64;
        let (header, known) = if let Some(c) = &confirmed {
            (&c.header, c.known)
        } else if let Some(r) = self.recorded().filter(|r| !empty && r.witnessed()) {
            let view = header::RecordedRegistration {
                header: &header::RecordedHeader::decode(&r.header).map_err(invalid)?,
                known: &r.known,
                worktree,
                now,
                code,
                lint,
                ignored_config,
            };
            return if first_stop {
                view.render_first_stop(display, room).map_err(invalid)
            } else {
                view.render_complete(display, room).map_err(render_error)
            };
        } else if first_stop {
            // No unwitnessed legacy or empty-startup fallback for first news.
            return Err(Error::InvalidQuery);
        } else {
            (&self.header, self.known.as_slice())
        };
        let view = header::Registration {
            header,
            known,
            worktree,
            now,
            code,
            lint,
            ignored_config,
        };
        if first_stop {
            view.render_first_stop(display, room).map_err(invalid)
        } else {
            view.render_complete(display, room).map_err(render_error)
        }
    }
}

pub(crate) enum Budget<'a> {
    Shared(usize),
    #[cfg_attr(
        not(feature = "daemon-allocator"),
        allow(dead_code, reason = "only shell drivers supply a host event")
    )]
    Shell(&'a squeal_hooks::Prepare),
}

impl context::Owed {
    fn present(
        &self,
        pin: &Pin,
        harness: Harness,
        display: &Display<'_>,
        sides: &lifecycle::Lines,
        confirmed: Option<context::Confirmed<'_>>,
        budget: Budget<'_>,
    ) -> Result<Prepared> {
        let render = |max| {
            self.seed
                .render_visible_complete(display, sides, confirmed, max)
        };
        let text = match budget {
            Budget::Shell(p) => {
                if &p.command != display.command {
                    return Err(Error::InvalidQuery);
                }
                squeal_hooks::shell::registration_with_tail(harness, p, self.primer, |room| {
                    render(room).map_err(|_| header::RenderError::Incomplete)
                })
                .map_err(invalid)?
            }
            Budget::Shared(max) => {
                header::with_tail(harness, display.command, self.primer, |room| {
                    render(
                        max.min(header::MESSAGE_CAP)
                            .checked_sub(header::MESSAGE_CAP - room)
                            .ok_or(Error::InvalidQuery)?,
                    )
                })?
            }
        };
        Ok(Prepared {
            text: Some(text),
            bundle: Bundle::new(pin)
                .registration(self.clear.clone(), clear)
                .map_err(invalid)?,
            vote: true,
            pi: (harness == Harness::Pi).then_some(PiRegistration::Included),
        })
    }
}

/// Missing main registered at Stop, from the *original* Open::AtStop seed.
/// No durable registration debt exists on this path.
pub fn at_stop(
    tx: &Transaction<'_>,
    pin: &Pin,
    seed: &context::Registration,
    display: &Display<'_>,
) -> Result<Option<J>> {
    if pin.key().identity().agent_id != "main"
        || pin.read(tx, Slot::RegistrationOwed)?.stored().is_some()
    {
        return Err(Error::InvalidQuery);
    }
    let (code, lint) = visible(&lines(tx, pin, display)?);
    if seed.known.is_empty() {
        return Ok(None);
    }
    seed.render_complete(display, code.as_ref(), lint.as_ref(), header::MESSAGE_CAP)
        .map_err(invalid)
        .map(Some)
}

pub(super) fn suppressed(tx: &Transaction<'_>, pin: &Pin, display: &Display<'_>) -> Result<Bundle> {
    let owed = context::owed(tx, pin)?.ok_or(Error::QueryReturnedNoRows)?;
    lines(tx, pin, display)?;
    Bundle::new(pin)
        .registration(owed.clear, clear)
        .map_err(invalid)
}

#[cfg(feature = "daemon-allocator")]
pub(crate) struct Admission {
    turn: crate::consumers::TurnStamp,
    debt: crate::consumers::Patch,
    seed: String,
    sides: lifecycle::Lines,
}

#[cfg(feature = "daemon-allocator")]
impl Prepared {
    /// Project inside Cut::project, or with no live inputs on a recorded read.
    /// Shell admission uses the actual event and stored primer, not host defaults.
    pub(crate) fn registration(
        tx: &Transaction<'_>,
        pin: &Pin,
        harness: Harness,
        display: &Display<'_>,
        inputs: Option<&crate::hook_view::Inputs<'_>>,
        budget: Budget<'_>,
    ) -> Result<(Self, Admission)> {
        let owed = context::owed(tx, pin)?.ok_or(Error::QueryReturnedNoRows)?;
        let sides = lifecycle::lines(
            tx,
            pin,
            display.command.as_str().ok_or(Error::InvalidQuery)?,
        )?;
        let confirmed = match inputs {
            Some(i) => owed.seed.confirm(tx, pin, i)?,
            None => None,
        };
        let prepared = owed.present(pin, harness, display, &sides, confirmed, budget)?;
        let saved = Admission {
            turn: pin.turn_stamp(tx)?,
            debt: owed.clear,
            seed: context::Registration::saved_digest(tx, pin)?,
            sides,
        };
        Ok((prepared, saved))
    }
}

#[cfg(feature = "daemon-allocator")]
impl Admission {
    pub(crate) fn revalidate(&self, tx: &Transaction<'_>, display: &Display<'_>) -> Result<bool> {
        let (pin, slot, before, _) = self.debt.retained();
        if !self.turn.current(tx)?
            || pin.read(tx, slot)?.stored() != before
            || context::Registration::saved_digest(tx, pin)? != self.seed
        {
            return Ok(false);
        }
        let sides = lifecycle::lines(
            tx,
            pin,
            display.command.as_str().ok_or(Error::InvalidQuery)?,
        )?;
        Ok(sides.code == self.sides.code && sides.lint == self.sides.lint)
    }
}
