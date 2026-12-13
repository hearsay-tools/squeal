use super::*;

impl Driver<'_> {
    pub(super) fn observe(
        &mut self,
        ctx: &mut Live<'_>,
        owner: &hook_view::Owner<'_>,
    ) -> Result<Next> {
        let lease = if self.phase == Phase::Precheck {
            None
        } else if self.phase == Phase::Decide && self.state.machine.ensure_if_stale() {
            // PrepareNews already won the poll. Silent contact can advance
            // our turn, so use Live's new pin, not the spent poll's checkout.
            Some(reserve(ctx)?)
        } else {
            Some(self.step.claim(ctx)?)
        };
        let c = consumer(ctx)?.clone();
        let command = self.step.prepare().command.clone();
        let process = self.step.prepare().process.clone();
        let presence = ctx.presence()?;
        let started = presence.started;
        // Inspection may only delay preparation. Never use it to deliver or end.
        let mode = if self.phase == Phase::Precheck && ctx.handle.last().is_ok_and(|o| o.running) {
            Mode::Pending(owner)
        } else {
            Mode::Fresh(owner)
        };
        #[cfg(test)]
        let (mode, presence) = if let Some(stopped) = self.probe.history {
            (
                Mode::History(ctx.env),
                context::Presence::down(squeal_presence::Down {
                    stopped,
                    ..Default::default()
                }),
            )
        } else {
            (mode, presence)
        };
        let req = hook_read::Request {
            pin: &c,
            turn: pin(ctx)?.turn(),
            harness: self.step.harness(),
            endpoint: !matches!(mode, Mode::History(_)),
            process: process.as_ref(),
            command: &command,
            at: now()?,
            end: ctx.deadline,
        };
        let plan = if self.phase == Phase::News {
            Plan::Both(hook_read::News {
                event: context::Event::Stop,
                edited: false,
                at_revision: None,
                handed: self.step.handed().then_some(c.generation()),
            })
        } else {
            Plan::Facts
        };
        req.observe(ctx.scratch, mode, presence, plan, |cut| {
            cut.recheck()?;
            if !ctx.presence().is_ok_and(|p| p.started == started) {
                return Ok(Err(Refusal::Conflict));
            }
            Ok(self.decide(ctx, lease, cut))
        })
        .map_err(unavailable)?
    }
}
