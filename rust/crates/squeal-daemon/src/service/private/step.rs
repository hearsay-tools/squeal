//! One checked entry: return a terminal frame and its optional suspended
//! vote, or local progress only after draining and closing this owner.
use super::*;
use rustix::fs::{Access as Mode, access};
use std::{ffi::OsStr, path::Path};

pub(crate) struct Packet<'a> {
    pub(super) scratch: &'a Scratch,
    token: &'a str,
    request: &'a Request,
    pub(super) settings: &'a Settings,
    pub(super) hook: &'a Hook,
    pub(super) op: &'a Operation,
}

impl<'a> Packet<'a> {
    pub(crate) fn new(scratch: &'a Scratch, token: &'a str, request: &'a Request) -> Result<Self> {
        let Request::Native { settings, op, hook } = request else {
            return Err(Refusal::Invalid);
        };
        if op.engine().is_some()
            || matches!(
                op,
                Operation::ResumeSlow { .. }
                    | Operation::PrivateVerdict
                    | Operation::Control { .. }
                    | Operation::Observe
            )
        {
            return Err(Refusal::Invalid);
        }
        // 149 checked the shape and canonical scratch root. Reject inputs that
        // cannot bind locally *before* even an unsuccessful open can invalidate
        // another child's suspension. with_call checks again under lifetime.
        if hook.session.as_str().is_none()
            || hook.agent.as_str().is_none()
            || !settings.env.contains_key(OsStr::new("PATH"))
            || settings
                .env
                .get(OsStr::new("HOME"))
                .is_some_and(|p| !Path::new(p).is_absolute())
            || !settings.bundle.is_file()
            || access(&settings.bundle, Mode::READ_OK).is_err()
            || [&settings.git, &settings.node]
                .iter()
                .any(|p| !p.is_file() || access(*p, Mode::EXEC_OK).is_err())
        {
            return Err(Refusal::Invalid);
        }
        Ok(Self {
            scratch,
            token,
            request,
            settings,
            hook,
            op,
        })
    }

    pub(super) fn encode(&self, reply: native::Reply) -> Result<Vec<u8>> {
        native::encode_reply(self.token, self.request, Ok(reply)).map_err(|_| Refusal::Invalid)
    }

    /// Run under exactly the supplied owner. with_call checks quiescence
    /// at binding and after the callback (including encoding). No Pending.
    pub(crate) fn step<P>(
        &self,
        mut owner: Private<Continuation>,
        by: Instant,
        drive: impl FnOnce(&mut Call<'_>) -> Result<ControlFlow<native::Reply, P>>,
    ) -> Result<ControlFlow<Output, (P, Instant)>> {
        let (source, end) = owner.scope();
        if source.clone_id() != self.scratch.clone_id() || end != by {
            owner.close().map_err(|_| Refusal::Unavailable)?;
            return Err(Refusal::Conflict);
        }
        let result = owner.with_call(self.settings, self.hook, None, |ctx| {
            let reply = match drive(ctx)? {
                Break(reply) => reply,
                Continue(progress) => return Ok(Continue((progress, ctx.deadline.min(by)))),
            };
            let held = match &reply {
                native::Reply::Hook {
                    reply:
                        Reply::Answer {
                            report: Some(id),
                            generation,
                            ..
                        },
                    ..
                } => {
                    let (consumer, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
                    if generation.as_ref() != Some(consumer.generation()) {
                        return Err(Refusal::Conflict);
                    }
                    Some((consumer.clone(), pin.clone(), id.clone()))
                }
                _ => None,
            };
            // 149 checks answer family, target, kept/renewal and the ban on Pending.
            Ok(Break((self.encode(reply)?, held)))
        });
        match result {
            Ok(Break((frame, Some((consumer, pin, report))))) => {
                let book = owner
                    .suspend(pin, report.clone())
                    .map_err(|_| Refusal::Unavailable)?;
                Ok(Break((
                    frame,
                    Some(Offer {
                        book,
                        consumer,
                        report,
                    }),
                )))
            }
            other => {
                owner.close().map_err(|_| Refusal::Unavailable)?;
                other.map(|outcome| outcome.map_break(|(frame, _)| (frame, None)))
            }
        }
    }
}
