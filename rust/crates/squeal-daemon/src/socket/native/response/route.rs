use super::*;

impl Expected {
    pub(super) fn route(&self, id: &str, reply: &HookReply) -> Result<Route, Refusal> {
        match (self.private, &self.op) {
            (true, Operation::PrivateVerdict | Operation::Admit { engine: None, .. })
                if id == "private" =>
            {
                Ok(Route::Private)
            }
            (
                false,
                Operation::Admit {
                    engine: Some(engine),
                    ..
                },
            ) if engine == id && hex(id) => Ok(Route::Engine(id.into())),
            (false, Operation::Admit { engine: None, .. }) if history(id) => {
                Ok(Route::History(id.into()))
            }
            (false, Operation::Control { epoch }) if epoch == id && history(id) => {
                Ok(Route::History(id.into()))
            }
            (false, Operation::Admit { .. })
                if id == "unbound"
                    && matches!(reply, HookReply::Pending { .. })
                    && self.can_observe() =>
            {
                Ok(Route::Unbound)
            }
            (false, Operation::ResumeSlow { .. }) if !matches!(reply, HookReply::Cancelled(_)) => {
                self.observe(id, reply)
            }
            (false, Operation::Observe) => self.observe(id, reply),
            _ => Err(Invalid),
        }
    }

    pub(super) fn first_fast(op: &Operation, hook: &Hook) -> bool {
        let Operation::Admit {
            engine: None,
            prior: Prior::Missing,
        } = op
        else {
            return false;
        };
        let Action::Prepare(p) = &hook.action else {
            return false;
        };
        // Missing active Stops are quiet except on Claude Code (H stop::enter).
        hook.agent == "main"
            && matches!(p.event, Event::Stop { active, guarded: false }
            if !active || hook.harness == Harness::ClaudeCode)
    }

    fn can_observe(&self) -> bool {
        if matches!(self.op, Operation::ResumeSlow { .. }) {
            return true;
        }
        let Operation::Admit {
            engine: None,
            prior: Prior::Expected(stamp),
        } = &self.op
        else {
            return self.first_fast;
        };
        match self.family {
            Family::Slow => self.main,
            Family::Wait => self.main && self.harness == Harness::ClaudeCode,
            Family::Fast => self.main == stamp.leave.is_none(),
            _ => false,
        }
    }

    // The control carries no original Prepare. Check the possible transitions
    // here, then narrow to that exact family and generation in Exchange.
    fn observe(&self, id: &str, reply: &HookReply) -> Result<Route, Refusal> {
        match reply {
            HookReply::Pending { .. } | HookReply::Cancelled(_) if id == "unbound" => {
                Ok(Route::Unbound)
            }
            HookReply::Answer {
                generation: Some(_),
                ..
            } if history(id) => Ok(Route::History(id.into())),
            HookReply::Pending { .. }
            | HookReply::Answer {
                generation: Some(_),
                ..
            } if self.main && hex(id) => Ok(Route::Engine(id.into())),
            _ => Err(Invalid),
        }
    }
}

impl Reply {
    /// Both socket paths have checked the frame and the poll ID. Reapply the
    /// original admission to this and every subsequent reply without changing
    /// its prior, even when the first engine itself returns Pending.
    pub(crate) fn into_poll(
        self,
        op: &Operation,
        original: &Hook,
        previous: &Route,
    ) -> Result<(Route, HookReply), Refusal> {
        let Self::Hook { route, reply } = self else {
            return Err(Invalid);
        };
        let request = Expected::live(op, original)?;
        let allowed = match previous {
            Route::Unbound if request.can_observe() => match &route {
                Route::Unbound => matches!(reply, HookReply::Pending { .. }),
                Route::History(_) => matches!(reply, HookReply::Answer { .. }),
                Route::Engine(_) => matches!(request.family, Family::Slow | Family::Wait),
                Route::Private => false,
            },
            Route::History(_) | Route::Engine(_) => previous == &route,
            _ => false,
        };
        if !allowed || !request.accepts(&route, &reply) {
            return Err(Invalid);
        }
        Ok((route, reply))
    }
}
