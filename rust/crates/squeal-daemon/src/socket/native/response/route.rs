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
            (
                false,
                Operation::Admit {
                    engine: None,
                    prior: Prior::Expected(stamp),
                },
            ) if id == "unbound" && matches!(reply, HookReply::Pending { .. }) => {
                match self.family {
                    Family::Slow if self.main => Ok(Route::Unbound),
                    Family::Wait if self.main && self.harness == Harness::ClaudeCode => {
                        Ok(Route::Unbound)
                    }
                    Family::Fast if self.main == stamp.leave.is_none() => Ok(Route::Unbound),
                    _ => Err(Invalid),
                }
            }
            (false, Operation::Observe) => self.observe(id, reply),
            _ => Err(Invalid),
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
