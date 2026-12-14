//! A short wait on absence, not a consumer or a receipt. The containing Engine
//! fixes the server, root and registration. The lifecycle epoch detects ABA.
use super::*;
use squeal_hooks::WaitId;
use std::sync::Mutex;

const MAX_WAITS: usize = 32;

#[derive(Default)]
pub(in crate::service::hooks) struct Absent {
    waits: Mutex<Vec<Wait>>,
}

struct Wait {
    id: WaitId,
    key: consumers::Key,
    harness: Harness,
    epoch: u64,
    deadline: Instant,
    // Checked out for inspection: cancellable, but not pollable again.
    parked: Option<Box<Parked>>,
}

fn table<'a>(ctx: &Live<'a>) -> Result<&'a Absent> {
    if ctx.pins.is_some() {
        return Err(Refusal::Conflict);
    }
    Ok(&ctx.engine_source()?.absent)
}

impl Wait {
    fn index(waits: &[Self], ctx: &Live<'_>, harness: Harness, id: &WaitId) -> Result<usize> {
        let epoch = ctx.engine_fence()?.absence_epoch();
        let now = Instant::now();
        waits
            .iter()
            .position(|w| {
                w.id == *id
                    && w.key == ctx.key
                    && w.harness == harness
                    && w.epoch == epoch
                    && now < w.deadline
            })
            .ok_or(Refusal::Conflict)
    }
}

// Any refusal after checkout ends this exact wait. A rotated token survives.
struct Checkout<'a> {
    table: &'a Absent,
    id: &'a WaitId,
}
impl Drop for Checkout<'_> {
    fn drop(&mut self) {
        self.table
            .waits
            .lock()
            .unwrap()
            .retain(|w| w.id != *self.id);
    }
}

pub(in crate::service::hooks::drive) fn control(
    ctx: &mut Live<'_>,
    hook: &Hook,
    id: &WaitId,
) -> Result<Reply> {
    let table = table(ctx)?;
    let parked = {
        let mut waits = table.waits.lock().unwrap();
        let index = Wait::index(&waits, ctx, hook.harness, id)?;
        if matches!(hook.action, Action::Cancel(_)) {
            waits.swap_remove(index);
            return Ok(Reply::Cancelled(id.clone()));
        }
        waits[index].parked.take().ok_or(Refusal::Conflict)?
    };
    let _checkout = Checkout { table, id };
    let step = Step::resume(ctx, *parked)?;
    drive_step(
        ctx,
        step,
        Some(id),
        None,
        #[cfg(test)]
        Probe::default(),
    )
}

pub(super) fn park(
    ctx: &Live<'_>,
    step: Step<'_>,
    state: FastState,
    prior: Option<&WaitId>,
    retry_ms: u32,
) -> Result<Reply> {
    let id = WaitId(receipts::token('w').map_err(refusal)?);
    let next = Wait {
        id: id.clone(),
        key: ctx.key.clone(),
        harness: step.entry().harness,
        epoch: ctx.engine_fence()?.absence_epoch(),
        deadline: step.entry().clock.by(state.machine.deadline()),
        parked: Some(Box::new(step.park_first(state))),
    };
    ctx.recheck()?;
    let mut waits = table(ctx)?.waits.lock().unwrap();
    let now = Instant::now();
    waits.retain(|w| w.deadline > now && w.epoch >= next.epoch);
    if next.deadline <= now || waits.iter().any(|w| w.id == id) {
        return Err(Refusal::Conflict);
    }
    if let Some(old) = prior {
        let index = Wait::index(&waits, ctx, next.harness, old)?;
        waits[index] = next;
    } else {
        if waits.len() >= MAX_WAITS || waits.iter().any(|w| w.key == next.key) {
            return Err(Refusal::Busy);
        }
        waits.push(next);
    }
    Ok(Reply::Pending { wait: id, retry_ms })
}

pub(super) fn win(ctx: &Live<'_>, harness: Harness, prior: Option<&WaitId>) -> Result<()> {
    ctx.recheck()?;
    if let Some(id) = prior {
        let mut waits = table(ctx)?.waits.lock().unwrap();
        let index = Wait::index(&waits, ctx, harness, id)?;
        waits.swap_remove(index);
    }
    Ok(())
}
