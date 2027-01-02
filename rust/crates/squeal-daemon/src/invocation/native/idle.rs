use super::*;
use std::ops::ControlFlow::{self, Break, Continue};

pub(super) type First = ControlFlow<(Reply, Option<Private>), Duration>;

impl Client {
    /// A private delay ends this entire pair. Only a terminal answer can
    /// leave an exchange for the stream handoff and original-pair verdict.
    pub(in crate::invocation) fn idle_step(
        mut self,
        expected: Stamp,
        hook: Hook,
        cancelled: &AtomicBool,
    ) -> Result<ControlFlow<Exchange, Duration>> {
        if !matches!(self.target, Target::Absent) {
            return Err(Error::Invalid);
        }
        let mut op = Operation::Admit {
            engine: None,
            prior: Prior::Expected(expected),
        };
        let (Reply::Hook { route, reply }, private) =
            (match self.first(&mut op, &hook, cancelled)? {
                Continue(delay) => {
                    active(cancelled, self.deadline)?;
                    return Ok(Continue(delay));
                }
                Break(outcome) => outcome,
            })
        else {
            return Err(Error::Invalid);
        };
        Exchange {
            client: self,
            op,
            original: hook,
            route,
            reply,
            private,
            line: None,
        }
        .received(cancelled)
        .map(Break)
    }
}
