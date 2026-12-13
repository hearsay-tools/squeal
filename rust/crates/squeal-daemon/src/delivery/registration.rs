use super::{Prepared, invalid, render::bounded};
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

fn lines(tx: &Transaction<'_>, pin: &Pin, display: &Display<'_>) -> Result<(Option<J>, Option<J>)> {
    let lines = lifecycle::lines(
        tx,
        pin,
        display.command.as_str().ok_or(Error::InvalidQuery)?,
    )?;
    // These are exclusive prefixes of 89's progress-only registration forms.
    let code = lines
        .code
        .filter(|s| !s.starts_with("Complexity: counting"));
    let lint = lines.lint.filter(|s| !s.starts_with("Lint: linting"));
    Ok((code.map(J::from), lint.map(J::from)))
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
    let (code, lint) = lines(tx, pin, display)?;
    let text = header::with_tail(harness, display.command, owed.primer, |max| {
        owed.seed.render(display, code.as_ref(), lint.as_ref(), max)
    })
    .map_err(invalid)?;
    Ok(Prepared {
        text: Some(bounded(text)?),
        bundle: Bundle::new(pin)
            .registration(owed.clear, clear)
            .map_err(invalid)?,
        vote: true,
        pi: (harness == Harness::Pi).then_some(PiRegistration::Included),
    })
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
    let (code, lint) = lines(tx, pin, display)?;
    if seed.known.is_empty() {
        return Ok(None);
    }
    seed.render(display, code.as_ref(), lint.as_ref(), header::MESSAGE_CAP)
        .map_err(invalid)
        .and_then(bounded)
        .map(Some)
}

pub(super) fn suppressed(tx: &Transaction<'_>, pin: &Pin, display: &Display<'_>) -> Result<Bundle> {
    let owed = context::owed(tx, pin)?.ok_or(Error::QueryReturnedNoRows)?;
    lines(tx, pin, display)?;
    Bundle::new(pin)
        .registration(owed.clear, clear)
        .map_err(invalid)
}
