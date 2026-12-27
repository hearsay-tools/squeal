//! 032-1066: the end of a turn beside tests that run. A silent end needs
//! evidence of all files that holds still between two reads. Beside many short
//! runs a result comes every few ms, so the Stop was refused until its time was
//! up. Now the first refused attempt that found nothing to tell ends the turn
//! on an inspection, as the late end of the Stop's waiter does (`idle.rs`): it
//! records what is pending and says nothing of what is current.
use super::*;

/// Each try takes a few ms. A result between its read and its write costs one.
const TRIES: usize = 5;

/// What a refused attempt had read.
pub(super) struct Attempt {
    stand: hook_read::Stand,
    /// The news it had: no failure, no pass, nothing of code or lint. None if
    /// it was refused before that.
    silent: Option<bool>,
}

enum Seen {
    /// Not only results moved, or there is more to say.
    Other,
    Untold,
    Nothing(stop::Idle, Box<hook_read::Guard>, bool),
}

impl Driver<'_> {
    /// An attempt that is refused before it reads anything leaves the one
    /// before it: the engine must stand there still.
    pub(super) fn attempted(&mut self, cut: &hook_read::Step<'_>) {
        let silent = || {
            let news = cut.delta.as_ref();
            news.is_none_or(|d| d.prepared.text.is_none())
        };
        self.attempt = cut.stand().map(|stand| Attempt {
            stand,
            silent: (self.phase != Phase::Precheck).then(silent),
        });
    }

    /// The reply of a Stop whose attempt was refused only because results came
    /// in, or None and it reads again. Not for a child, and not where a policy
    /// can hold the turn: those need the whole proof.
    pub(super) fn beside_runs(
        &mut self,
        ctx: &mut Live<'_>,
        owner: &hook_read::Owner<'_>,
    ) -> Option<Reply> {
        if matches!(self.step.prepare().event, Event::SubagentStop { .. }) {
            return None;
        }
        let mut attempt = self.attempt.take()?;
        let reply = self.end_beside(ctx, owner, &mut attempt);
        // The engine may only save a result now. The next refusal asks again.
        self.attempt = Some(attempt);
        reply
    }

    fn end_beside(
        &mut self,
        ctx: &mut Live<'_>,
        owner: &hook_read::Owner<'_>,
        attempt: &mut Attempt,
    ) -> Option<Reply> {
        for _ in 0..TRIES {
            match self.look(ctx, owner, attempt) {
                // The same read that the end is written on has no untold
                // failure, so one that is recorded at any time before is told.
                Ok(Seen::Untold) => return self.tell(ctx).ok().flatten(),
                Ok(Seen::Nothing(idle, guard, nudge)) => {
                    if attempt.silent.is_none() && !self.no_side_news(ctx) {
                        return None;
                    }
                    attempt.silent = Some(true);
                    match self.end_unproven(ctx, idle, guard, nudge) {
                        Ok(Some(reply)) => return Some(reply),
                        Ok(None) => (),
                        Err(_) => return None,
                    }
                }
                Err(miss) if miss.moved => (),
                Ok(Seen::Other) | Err(_) => return None,
            }
        }
        None
    }

    fn look(
        &self,
        ctx: &Live<'_>,
        owner: &hook_read::Owner<'_>,
        attempt: &Attempt,
    ) -> std::result::Result<Seen, Miss> {
        // An edit that is being taken in withdraws the keys first. A failure
        // without one would be lost here (`recorded.rs`).
        if ctx.presence()?.looking() {
            return Ok(Seen::Other);
        }
        let harness = self.step.entry().harness;
        ctx.project_or(
            harness,
            self.step.prepare(),
            Mode::Pending(owner),
            Plan::Facts,
            Miss::read,
            |cut, _| {
                let facts = cut.facts.as_ref().ok_or(io::ErrorKind::InvalidData)?;
                if !cut.only_results_since(&attempt.stand) || facts.may_hold() {
                    return Ok(Seen::Other);
                }
                if facts.undelivered_failure() {
                    return Ok(Seen::Untold);
                }
                if attempt.silent == Some(false) || !facts.entries().is_empty() || self.waits(facts)
                {
                    return Ok(Seen::Other);
                }
                cut.recheck()?;
                let idle = facts.end_turn(false, None);
                let nudge = facts.fast.lane_pending && facts.view(None).endpoint;
                Ok(Seen::Nothing(idle, Box::new(cut.guard), nudge))
            },
        )
    }

    /// The Stop waits for quick tests before it prepares the news.
    fn waits(&self, facts: &stop_facts::Facts<'_>) -> bool {
        let mut view = facts.view(self.step.clean_head().flatten());
        view.turn = self.turn;
        let mut next = self.state.machine.clone();
        let now = self.step.entry().clock.now();
        let action = next.poll(now, &view, &facts.required(), &facts.fast);
        !matches!(
            action,
            FastAction::PrepareNews { register: false } | FastAction::End(_)
        )
    }

    /// Nothing of code or lint, from what is recorded. The tests' news are in
    /// the facts.
    fn no_side_news(&self, ctx: &Live<'_>) -> bool {
        let Ok(consumer) = consumer(ctx) else {
            return false;
        };
        let plan = Plan::News(hook_read::News {
            event: context::Event::Stop,
            edited: false,
            at_revision: None,
            handed: self.step.entry().handed.then_some(consumer.generation()),
        });
        let (harness, mode) = (self.step.entry().harness, Mode::Unanswered(ctx.env));
        ctx.project(harness, self.step.prepare(), mode, plan, |cut, _| {
            Ok(cut.delta.is_none_or(|d| d.prepared.text.is_none()))
        })
        .unwrap_or(false)
    }

    /// None if the store moved since the read.
    fn end_unproven(
        &mut self,
        ctx: &mut Live<'_>,
        idle: stop::Idle,
        guard: Box<hook_read::Guard>,
        nudged: bool,
    ) -> Result<Option<Reply>> {
        let lease = self.lease(ctx)?;
        let reply = self.reply(ctx, None, None)?;
        checked(&reply)?;
        let action = Write::End {
            idle,
            at_revision: None,
        };
        #[cfg(test)]
        if let Some(run) = hook_read::BEFORE_END.take() {
            run();
        }
        match lease.immediate(ctx, action, move |tx| guard.revalidate(tx)) {
            Ok(Applied::Done) => (),
            Ok(Applied::Moved) | Err(Refusal::Conflict) => return Ok(None),
            Err(refusal) => return Err(refusal),
        }
        if nudged {
            decide::nudge(ctx)?;
        } else {
            ctx.nudge_lint()?;
        }
        match self.finish(ctx, reply)? {
            Next::Done(reply) => Ok(Some(reply)),
            _ => Err(Refusal::Failed),
        }
    }
}
