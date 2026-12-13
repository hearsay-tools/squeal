//! One waiting Stop. The selected owner, not the caller, records the wait.
use super::super::engine::Selection;
use super::{Admission, Event, Fault, Path, Prepared, Root, active, native};
use squeal_daemon::socket::native::Prior;

pub(super) fn prepare(
    root: &Root,
    dev: &Path,
    request: Admission<'_>,
) -> Result<Option<Prepared>, Fault> {
    let call = request.call();
    if call.input.agent.is_some() || !matches!(call.event, Event::StopSlow { guarded: false }) {
        return Ok(None);
    }
    // Capture Main before selection, never adopt a replacement during Stats.
    let Some(stamp) = native::observed(root, call)? else {
        return Ok(None);
    };
    active(request.entry(), request.by())?;
    let (client, engine) = Selection::new(root, dev, request.by())
        .lookup_checked(|| super::cancelled(request.entry()))?;
    request
        .admit(client, engine, Prior::Expected(stamp), None, false)
        .map(Some)
}

#[cfg(test)]
mod tests;
