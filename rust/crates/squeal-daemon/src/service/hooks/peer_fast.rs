//! One registered Fast observation on an inactive root. Only 213 owns
//! the literal inputs and wait token. Git runs between checked admissions.
use super::*;
use crate::{
    hook_presence::Git,
    socket::native::{Prior, Route, Stamp},
};
use drive::fast::history::{self as fast, Progress, Request};
use squeal_json::to_string;
use squeal_keys::digest::sha256;
use std::{
    ops::ControlFlow::{Break, Continue},
    time::Duration,
};

pub(in crate::service) enum Input {
    /// The expected turn, and the exact History epoch when the route has
    /// one (tag 18 never mints a binding, 032-384).
    Start(Stamp, Option<String>),
    Resume(Resume),
}

pub(in crate::service) struct Resume(Box<Saved>);

struct Saved {
    expected: Stamp,
    epoch: String,
    event: [u8; 32],
    progress: Progress,
}

impl Input {
    pub(in crate::service) fn expected(prior: &Prior) -> Result<Self> {
        let Prior::Expected(stamp) = prior else {
            return Err(Refusal::Invalid);
        };
        Ok(Self::Start(stamp.clone(), None))
    }
}

/// Reserve the unbound slot with this bound. Step also caps the actual
/// decision by the monotonic clock sampled at initial admission.
pub(in crate::service) fn expiry(hook: &Hook, end: Instant) -> Result<Instant> {
    let Action::Prepare(p) = &hook.action else {
        return Err(Refusal::Invalid);
    };
    let anchor = Instant::now();
    let elapsed = now()?.saturating_sub(p.started_ms).max(0) as u64;
    let by = end.min(anchor + Duration::from_millis(2000u64.saturating_sub(elapsed)));
    #[cfg(test)]
    let by = crate::service::faults::peer_clock::deadline(anchor, by, end);
    registry::check(by)?;
    Ok(by)
}

impl Resume {
    pub(in crate::service) fn retained_bytes(&self) -> Result<usize> {
        let s = &self.0;
        // Registered Stop never has first-registration text. The policy
        // machine and local Leave stamp are fixed-size.
        [
            size_of::<Self>(),
            size_of::<Saved>(),
            s.epoch.capacity(),
            s.expected.generation.0.capacity(),
            s.expected.leave.as_ref().map_or(0, |l| l.nonce.capacity()),
            s.progress.head_bytes(),
        ]
        .into_iter()
        .try_fold(0usize, usize::checked_add)
        .ok_or(Refusal::TooLarge)
    }
}

impl Service {
    /// Use the original Prepare even on Poll. Only publish the encoded
    /// pending token after this returns Continue. A refusal is final.
    pub(in crate::service) fn peer_fast_step<O: observations::Output>(
        &self,
        settings: &Settings,
        hook: &Hook,
        input: Input,
        mut end: Instant,
        output: &mut O,
    ) -> Result<observations::Outcome<Resume, O::Delay>> {
        let event = sha256(&[to_string(&hook.encode()?).as_bytes()]);
        let (stamp, mut epoch, mut state) = match input {
            Input::Start(stamp, epoch) => (stamp, epoch, None),
            Input::Resume(Resume(saved)) => {
                if saved.event != event {
                    return Err(Refusal::Conflict);
                }
                (saved.expected, Some(saved.epoch), Some(saved.progress))
            }
        };
        let prior = Prior::Expected(stamp);
        let mut won = false;
        loop {
            if let Some(progress) = &state {
                end = end.min(progress.expiry());
            }
            // Each harness keeps its own validator: shell from tag 12, Pi and
            // OpenCode only from tag 18 (032-384).
            let js = matches!(hook.harness, Harness::Pi | Harness::OpenCode);
            let outcome = HistoryAccess(self).admit_as(
                js,
                settings,
                hook,
                HistoryRequest::Prepare(None),
                epoch.as_deref(),
                end,
                |h| {
                    let id = h.epoch().to_owned();
                    let ctx = h.call()?;
                    let next = fast::run(ctx, hook, &prior, state.take(), || {
                        won = won || output.win();
                        won
                    })?;
                    let result = match next {
                        Break(reply) => Break(Break(output.answer(Route::History(id), reply)?)),
                        Continue((Request::ReadTree(by), progress)) => Continue((id, by, progress)),
                        Continue((Request::Delay(ms), progress)) => {
                            let Prior::Expected(expected) = &prior else {
                                unreachable!()
                            };
                            let saved = Saved {
                                expected: expected.clone(),
                                epoch: id,
                                event,
                                progress,
                            };
                            Break(Continue((Resume(Box::new(saved)), output.delay(ms)?)))
                        }
                    };
                    if let Some((_, pin)) = &ctx.pins {
                        ctx.book.quiescent(pin).map_err(refusal)?;
                    }
                    Ok(result)
                },
            )?;
            match outcome {
                Break(outcome) => return Ok(outcome),
                Continue((id, by, mut progress)) => {
                    epoch = Some(id);
                    #[cfg(test)]
                    crate::service::faults::peer_clock::before_git();
                    progress.probe(
                        Git {
                            scratch: &self.scratch,
                            settings,
                        },
                        by,
                    )?;
                    #[cfg(test)]
                    crate::service::faults::peer_clock::after_git();
                    state = Some(progress);
                }
            }
        }
    }
}
