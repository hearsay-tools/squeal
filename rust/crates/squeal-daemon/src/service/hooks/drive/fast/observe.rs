use super::*;

/// How old the news' comparison with the disk may be for a silent end. The end
/// compares all evidence of the engine and the store once more, but neither
/// knows of an edit that the watcher has not reported yet. So this bounds how
/// late such an edit can be missed, as one just after the Stop is. The end
/// comes some ms after the news. Behind a slow writer it compares again.
const PROVED: Duration = Duration::from_millis(100);

pub(super) enum Source<'a> {
    Live(&'a hook_read::Owner<'a>),
    Recorded(&'a squeal_policy::LoadedPolicy),
}

impl<'a> Driver<'a> {
    pub(super) fn new(step: Step<'a>, state: FastState, turn: u64) -> Self {
        let phase = if state.machine.ensure_if_stale() {
            Phase::Precheck
        } else {
            Phase::Decide
        };
        Self {
            state,
            phase,
            turn,
            step,
            owes: recorded::Owes::Nothing,
            first: true,
            proved: None,
            attempt: None,
            pi: None,
            debt: None,
            #[cfg(test)]
            probe: Probe::default(),
        }
    }

    /// A miss that moved had no effect and left the machine as it was.
    pub(super) fn observe(
        &mut self,
        ctx: &mut Live<'_>,
        source: Source<'_>,
        by: Instant,
    ) -> std::result::Result<Next, Miss> {
        let lease = match self.phase {
            Phase::Precheck => None,
            _ => Some(self.lease(ctx)?),
        };
        let proved = self.proved.take();
        let c = consumer(ctx)?.clone();
        let command = self.step.prepare().command.clone();
        let process = self.step.prepare().process.clone();
        // Inspection may only delay preparation. Never use it to deliver, and to
        // end only beside runs (`arriving.rs`).
        let mode = match source {
            Source::Recorded(_) => Mode::RecordedStop(ctx.env),
            Source::Live(o)
                if self.phase == Phase::Precheck
                    && ctx.engine()?.last().is_ok_and(|o| o.running) =>
            {
                Mode::Pending(o)
            }
            Source::Live(o) => Mode::Fresh(o),
        };
        #[cfg(test)]
        let mode = if self.probe.history.is_some() {
            Mode::History(ctx.env)
        } else {
            mode
        };
        // The news after this look is compared with the disk, and so are all
        // other ways from here (032-1066).
        if let Mode::Fresh(owner) = mode
            && std::mem::take(&mut self.first)
            && self.phase == Phase::Precheck
        {
            owner.pin_uncompared(true, by).map_err(miss)?;
        }
        let req = hook_read::Request {
            writing: None,
            pin: &c,
            turn: pin(ctx)?.turn(),
            harness: self.step.entry().harness,
            endpoint: matches!(mode, Mode::Fresh(_) | Mode::Pending(_)),
            process: process.as_ref(),
            command: &command,
            at: now()?,
            end: by,
        };
        let plan = if self.phase == Phase::News {
            Plan::Both(hook_read::News {
                event: context::Event::Stop,
                edited: false,
                at_revision: None,
                handed: self.step.entry().handed.then_some(c.generation()),
            })
        } else {
            Plan::Facts
        };
        #[cfg(test)]
        let history = self.probe.history;
        project_with(
            ctx,
            req,
            mode,
            plan,
            miss,
            #[cfg(test)]
            history,
            |cut, ctx, started| {
                if matches!(mode, Mode::Fresh(_) | Mode::Pending(_)) {
                    self.attempted(&cut);
                }
                if self.phase == Phase::Precheck
                    && let Some(facts) = &cut.facts
                {
                    self.owes.saw(facts.undelivered_failure());
                }
                if let Source::Recorded(original) = source
                    && cut.guard.external().policy() != original
                {
                    return Ok(Err(Refusal::Conflict));
                }
                // PrepareNews is only an internal transition. On a pinned
                // fresh cut News will confirm the very same engine evidence
                // before its first effect. A wait or tree read must check now.
                if self.phase == Phase::Precheck && matches!(mode, Mode::Fresh(_)) {
                    let facts = cut.facts.as_ref().ok_or(io::ErrorKind::InvalidData)?;
                    let mut view = facts.view(self.step.clean_head().flatten());
                    view.turn = self.turn;
                    let mut next = self.state.machine.clone();
                    if matches!(
                        next.poll(
                            self.step.entry().clock.now(),
                            &view,
                            &facts.required(),
                            &facts.fast
                        ),
                        FastAction::PrepareNews { register: false }
                    ) {
                        cut.before_news()?;
                        if !ctx.presence().is_ok_and(|p| p.started == started) {
                            return Ok(Err(Refusal::Conflict));
                        }
                        self.state.machine = next;
                        return Ok(Ok(Next::Again(Phase::News)));
                    }
                }
                if proved.is_some_and(|at| at.elapsed() < PROVED) && self.ends_silently(&cut) {
                    cut.before_silent_end()?;
                } else {
                    cut.recheck()?;
                    self.proved = (self.phase == Phase::News).then(Instant::now);
                }
                if !ctx.presence().is_ok_and(|p| p.started == started) {
                    return Ok(Err(Refusal::Conflict));
                }
                Ok(self.decide(ctx, lease, cut))
            },
        )?
        .map_err(Miss::from)
    }
}

impl Driver<'_> {
    pub(super) fn lease<'b>(&mut self, ctx: &Live<'b>) -> Result<Lease<'b>> {
        if self.phase == Phase::Decide && self.state.machine.ensure_if_stale() {
            // PrepareNews already won the poll. Silent contact can advance
            // our turn, so use Live's new pin, not the spent poll's checkout.
            return reserve(ctx);
        }
        self.step.claim(ctx)
    }

    /// Whether `decide` will end the turn without a word, on this cut.
    fn ends_silently(&self, cut: &hook_read::Step<'_>) -> bool {
        let Some(facts) = cut.facts.as_ref().filter(|_| cut.delta.is_none()) else {
            return false;
        };
        let mut view = facts.view(self.step.clean_head().flatten());
        view.turn = self.turn;
        let mut next = self.state.machine.clone();
        let now = self.step.entry().clock.now();
        let action = next.poll(now, &view, &facts.required(), &facts.fast);
        self.phase == Phase::Decide && matches!(action, FastAction::End(_))
    }
}

/// Absence permits only the decision to wait. Never seed, claim freshness or
/// retain this observation for the eventual registered Stop decision.
pub(super) fn grace(
    ctx: &Live<'_>,
    owner: &hook_read::Owner<'_>,
    step: &Step<'_>,
    state: &mut FastState,
) -> Result<Option<stop::Pending>> {
    let mut reads = 0;
    loop {
        reads += 1;
        let began = Instant::now();
        match look(ctx, owner, step, state) {
            Ok(wait) => return Ok(wait),
            Err(miss) => reread::again(ctx, miss, reads, began)?,
        }
    }
}

fn look(
    ctx: &Live<'_>,
    owner: &hook_read::Owner<'_>,
    step: &Step<'_>,
    state: &mut FastState,
) -> std::result::Result<Option<stop::Pending>, Miss> {
    use squeal_scheduler::Phase;
    let clock = step.entry().clock;
    let machine = &mut state.machine;
    let original = state.absence.as_ref().ok_or(Refusal::Conflict)?;
    // Don't require an inspection when setup already consumed the grace.
    if machine.grace(clock.now(), true, false).is_none() {
        return Ok(None);
    }
    let engine = owner.inspect(ctx.deadline).map_err(unavailable)?;
    #[cfg(test)]
    if let Some(run) = hook_read::BEFORE_STORE.take() {
        run();
    }
    let mut ext = owner
        .external(
            now()?,
            step.prepare().process.as_ref(),
            ctx.presence()?,
            ctx.deadline,
        )
        .map_err(unavailable)?;
    ext.retain_previous(engine.loaded()).map_err(unavailable)?;
    if engine.fresh
        || engine.loaded() != ext.policy()
        || engine.registration != ctx.engine()?.incarnation()
    {
        return Err(Refusal::Conflict.into());
    }
    let (pending, held) = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        if !original.current(tx, &ctx.key)? {
            return Ok(None);
        }
        let status = ext.absent_status(tx, &ctx.key)?;
        // An edit recorded between the two reads (032-917).
        if engine.revision != status.revision {
            return Err(hook_read::Moved::sql("the store has another revision"));
        }
        let (stored, _) = stop_facts::stored_pending(&status.raw)?;
        // An inspection has no keyed/current proof. A file phase alone
        // cannot turn an unkeyed file into a pending check (115).
        let fast = status.keys.iter().any(|key| {
            let f = &key.test_file;
            key.key.is_some()
                && engine
                    .files
                    .binary_search_by(|l| (&l.project, &l.path).cmp(&(&f.project, &f.path)))
                    .is_ok_and(|index| {
                        let file = &engine.files[index];
                        file.owner.as_deref() == Some(squeal_policy::TESTS_GROUP)
                            && matches!(file.phase, Some(Phase::Queued | Phase::Running(_)))
                    })
        });
        Ok(Some((
            stored || status.header.pending || fast,
            status.header.worktree_held(),
        )))
    })
    .map_err(miss)?
    .ok_or(Refusal::Conflict)?;
    hook_read::check_policy(ctx.env.root(), ext.policy()).map_err(unavailable)?;
    ctx.recheck()?;
    Ok(machine.grace(
        clock.now(),
        pending || engine.refining,
        held || engine.hold_until.is_some() || engine.conflict,
    ))
}
