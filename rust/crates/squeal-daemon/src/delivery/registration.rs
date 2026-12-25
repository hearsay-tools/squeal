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
use squeal_text::js;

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

/// Whether the unpaid registration of this pin left all that its text needs.
#[cfg(feature = "daemon-allocator")]
pub(crate) fn saved(tx: &Transaction<'_>, pin: &Pin, command: &J) -> bool {
    matches!(context::owed(tx, pin), Ok(Some(_)))
        && command
            .as_str()
            .is_some_and(|command| lifecycle::lines(tx, pin, command).is_ok())
}

fn lines(tx: &Transaction<'_>, pin: &Pin, display: &Display<'_>) -> Result<lifecycle::Lines> {
    lifecycle::lines(
        tx,
        pin,
        display.command.as_str().ok_or(Error::InvalidQuery)?,
    )
}

fn visible(lines: &lifecycle::Lines) -> (Option<J>, Option<J>) {
    let line = |text: &Option<String>, in_progress: bool| {
        text.as_deref().filter(|_| !in_progress).map(J::from)
    };
    (
        line(&lines.code, lines.code_in_progress),
        line(&lines.lint, lines.lint_in_progress),
    )
}

fn clear(tx: &Transaction<'_>, pin: &Pin) -> Result<()> {
    context::forget(tx, pin)?;
    lifecycle::forget_lines(tx, pin)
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
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn render_first_stop(
        &self,
        display: &Display<'_>,
        sides: &lifecycle::Lines,
        confirmed: Option<context::Confirmed<'_>>,
        room: usize,
    ) -> Result<J> {
        self.render_seed(display, sides, confirmed, room, true)
    }

    fn render_seed(
        &self,
        display: &Display<'_>,
        sides: &lifecycle::Lines,
        confirmed: Option<context::Confirmed<'_>>,
        room: usize,
        first_stop: bool,
    ) -> Result<J> {
        let (code, lint) = visible(sides);
        let (code, lint) = (code.as_ref(), lint.as_ref());
        // An unlisted startup without results or tiers makes no match claim.
        // Preserve the original startup advice and its exact cap budget.
        let empty = !self.header.listed
            && self.known.is_empty()
            && self.more.is_empty()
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
        let (header, known, more) = if let Some(c) = &confirmed {
            (&c.header, c.known, c.more)
        } else if let Some(r) = self.recorded().filter(|r| !empty && r.witnessed()) {
            let view = header::RecordedRegistration {
                header: &header::RecordedHeader::decode(&r.header).map_err(invalid)?,
                known: &r.known,
                more: r.more,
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
            (&self.header, self.known.as_slice(), self.more)
        };
        let view = header::Registration {
            header,
            known,
            more,
            worktree,
            now,
            code,
            lint,
            ignored_config,
        };
        if first_stop {
            return view.render_first_stop(display, room).map_err(invalid);
        }
        if empty || confirmed.is_some() || self.recorded().is_none_or(|r| !r.short) {
            return view.render_complete(display, room).map_err(render_error);
        }
        let revision = header.revision();
        let first = js!["SQUEAL · registered at revision ", revision.clone()];
        let line = js![
            "\nRecorded at revision ",
            revision,
            "; workspace not confirmed."
        ];
        let text = room
            .checked_sub(line.len_utf16())
            .ok_or(header::RenderError::Incomplete)
            .and_then(|room| view.render_complete(display, room))
            .map_err(render_error)?;
        let (at, end) = (first.len_utf16(), text.len_utf16());
        Ok(js![text.slice(0, at), line, text.slice(at, end)])
    }
}

pub enum Budget<'a> {
    Shared(usize),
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
        let render = |max| self.seed.render_seed(display, sides, confirmed, max, false);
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

pub(super) fn suppressed(tx: &Transaction<'_>, pin: &Pin, display: &Display<'_>) -> Result<Bundle> {
    let owed = context::owed(tx, pin)?.ok_or(Error::QueryReturnedNoRows)?;
    lines(tx, pin, display)?;
    Bundle::new(pin)
        .registration(owed.clear, clear)
        .map_err(invalid)
}

pub struct Admission {
    turn: crate::consumers::TurnStamp,
    debt: crate::consumers::Patch,
    seed: String,
    sides: lifecycle::Lines,
}

impl Prepared {
    /// Project inside Cut::project, or with no live inputs on a recorded read.
    /// Shell admission uses the actual event and stored primer, not host defaults.
    pub fn registration(
        tx: &Transaction<'_>,
        pin: &Pin,
        harness: Harness,
        display: &Display<'_>,
        inputs: Option<&crate::hook_read::Inputs<'_>>,
        budget: Budget<'_>,
    ) -> Result<(Self, Admission)> {
        let owed = context::owed(tx, pin)?.ok_or(Error::QueryReturnedNoRows)?;
        let sides = lines(tx, pin, display)?;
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

impl Admission {
    /// The authority alone: the same turn still owes the same saved seed.
    pub(crate) fn owed(&self, tx: &Transaction<'_>) -> Result<bool> {
        let (pin, slot, before, _) = self.debt.retained();
        Ok(self.turn.current(tx)?
            && pin.read(tx, slot)?.stored() == before
            && context::Registration::saved_digest(tx, pin)? == self.seed)
    }

    pub fn revalidate(&self, tx: &Transaction<'_>, display: &Display<'_>) -> Result<bool> {
        Ok(self.owed(tx)? && lines(tx, self.debt.retained().0, display)? == self.sides)
    }
}

#[test]
fn visibility_depends_on_progress_not_wording() {
    let lines = lifecycle::Lines {
        code: Some("Complexity: counting done".into()),
        lint: Some("Working".into()),
        code_in_progress: false,
        lint_in_progress: true,
    };
    assert_eq!(
        visible(&lines),
        (Some("Complexity: counting done".into()), None)
    );
}
