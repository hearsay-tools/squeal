//! No peer, token or vote. Only the original pair may finish its first Stop.
use super::*;
use crate::service::hooks::{drive::FirstStep, peer_fast};

impl Packet<'_> {
    pub(super) fn first(&self, prior: &Prior, by: Instant) -> Result<Output> {
        let mut end = peer_fast::expiry(self.hook, by)?;
        let mut resume = None;
        loop {
            let step = self.admit_step(end, |ctx| {
                // The pair is the only caller. Recheck its deadline just before opening.
                let step = ctx.recorded_first(self.hook, prior, resume, || registry::check(end))?;
                Ok(match step {
                    FirstStep::Done(reply) => Break(reply),
                    pause => Continue(pause),
                })
            })?;
            let (pause, limit) = match step {
                Break(output) => return Ok(output),
                Continue(paused) => paused,
            };
            // No lifetime, writer or entry lock survives admit_step.
            end = limit;
            registry::check(end)?;
            resume = Some(match pause {
                FirstStep::Delay(state, ms) => {
                    thread::sleep(
                        Duration::from_millis(ms.into())
                            .min(end.saturating_duration_since(Instant::now())),
                    );
                    state
                }
                FirstStep::Tree(tree, _) => tree.outside(self.scratch, self.settings)?,
                FirstStep::Done(_) => unreachable!("terminal answer encoded under admission"),
            });
        }
    }
}
