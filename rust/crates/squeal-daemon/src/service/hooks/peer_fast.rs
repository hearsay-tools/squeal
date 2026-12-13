//! One registered Fast observation on an inactive root. Only 213 owns
//! the literal inputs and wait token. Git runs between checked admissions.
use super::*;
use crate::{
    hook_presence::Git,
    socket::native::{Prior, Route, Stamp},
};
use drive::fast::history::{self as fast, Progress, Request};
use squeal_json::{Value, object, to_string};
use squeal_keys::digest::sha256;
use std::{
    ops::ControlFlow::{self, Break, Continue},
    time::Duration,
};

pub(in crate::service) enum Input {
    Start(Stamp),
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
        Ok(Self::Start(stamp.clone()))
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

type Outcome = ControlFlow<Value, (Resume, u32)>;

impl Service {
    /// Call with the original Prepare even on Poll. On Continue, park in
    /// 213 and encode Unbound Pending there. A refusal is final.
    pub(in crate::service) fn peer_fast(
        &self,
        settings: &Settings,
        hook: &Hook,
        input: Input,
        mut end: Instant,
        win: impl FnOnce() -> bool,
        encode: impl FnOnce(Option<Route>, squeal_hooks::Reply) -> Reply,
    ) -> Result<Outcome> {
        let event = sha256(&[to_string(&hook.encode()?).as_bytes()]);
        let (stamp, mut epoch, mut state) = match input {
            Input::Start(stamp) => (stamp, None, None),
            Input::Resume(Resume(saved)) => {
                if saved.event != event {
                    return Err(Refusal::Conflict);
                }
                (saved.expected, Some(saved.epoch), Some(saved.progress))
            }
        };
        let prior = Prior::Expected(stamp);
        let mut win = Some(win);
        let mut encode = Some(encode);
        loop {
            if let Some(progress) = &state {
                end = end.min(progress.expiry());
            }
            let mut pause = None;
            let value = HistoryAccess(self).admit(
                settings,
                hook,
                HistoryRequest::Prepare(None),
                end,
                |h| {
                    if epoch.as_deref().is_some_and(|e| e != h.epoch()) {
                        return Err(Refusal::Conflict);
                    }
                    let epoch = epoch.get_or_insert_with(|| h.epoch().to_owned());
                    let ctx = h.call()?;
                    let next = fast::run(ctx, hook, &prior, state.take(), || {
                        win.take().is_none_or(|f| f())
                    })?;
                    let reply = match next {
                        Break(reply) => encode.take().ok_or(Refusal::Conflict)?(
                            Some(Route::History(epoch.clone())),
                            reply,
                        )?,
                        Continue(p) => {
                            pause = Some(p);
                            object! {}
                        }
                    };
                    if let Some((_, pin)) = &ctx.pins {
                        ctx.book.quiescent(pin).map_err(refusal)?;
                    }
                    Ok(reply)
                },
            )?;
            match pause {
                None => return Ok(Break(value)),
                Some((Request::ReadTree(by), mut progress)) => {
                    progress.probe(
                        Git {
                            scratch: &self.scratch,
                            settings,
                        },
                        by,
                    )?;
                    state = Some(progress);
                }
                Some((Request::Delay(ms), progress)) => {
                    let Prior::Expected(expected) = prior else {
                        unreachable!()
                    };
                    let saved = Saved {
                        expected,
                        epoch: epoch.ok_or(Refusal::Conflict)?,
                        event,
                        progress,
                    };
                    return Ok(Continue((Resume(Box::new(saved)), ms)));
                }
            }
        }
    }
}
