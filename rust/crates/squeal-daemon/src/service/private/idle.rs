//! A single guarded observation. The caller must select again on delay.
use super::*;
use crate::{socket::native::idle, writer};
use squeal_store::StoreKind;

pub(super) fn observe(
    scratch: &Scratch,
    token: &str,
    request: &Request,
    by: Instant,
) -> Result<Output> {
    let packet = Packet::new(scratch, token, request)?;
    let stamp = idle::expected(token, request).map_err(|_| Refusal::Invalid)?;
    let prior = Prior::Expected(stamp.clone());
    let hook = packet.hook;
    let step = packet.admit_step(by, |ctx| {
        ctx.owner.exclusive(ctx.deadline, || {
            ctx.recheck()?;
            let local = ctx.pins.as_ref().map(|(c, _)| c);
            writer::snapshot(scratch, StoreKind::Main, |tx| {
                consumers::compare_prior(tx, &ctx.key, local, hook, &prior)
            })
            .map_err(|_| Refusal::Conflict)?;
            ctx.recheck()
        })?;
        // 195 intersects the step limit with the original Prepare start
        // plus timeout, reserving the extra two seconds for Seen only.
        ctx.history_idle(hook, by, || Instant::now() < by)
    })?;
    match step {
        Break(output) => Ok(output),
        Continue((delay, _)) => {
            registry::check(by)?;
            let frame = idle::encode(token, request, delay).map_err(|_| Refusal::Invalid)?;
            Ok((frame, None))
        }
    }
}
