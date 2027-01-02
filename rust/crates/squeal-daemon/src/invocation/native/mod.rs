//! One native prelude OR admission. The provider chooses the endpoint and
//! supplies the original clock. No discovery, launch policy, fallback or replay.
mod controls;
mod idle;
use std::ops::ControlFlow::{Break, Continue};

use crate::{
    scratch::Scratch,
    socket::{
        self, Pong, Refusal, Request, Settings,
        native::{self, Operation, Prior, Reply, Route, Stamp},
        pair::Pair,
    },
};
use squeal_hooks::{Hook, Reply as H};
use std::{
    io,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub enum Target {
    Ready(Pong),
    /// Only after confirmed absence. The private owner must independently
    /// prove it again under exclusive lifetime before touching any state.
    Absent,
}

/// One operation on the explicitly initialized clone. Use the same literal
/// settings, entry deadline and cancellation flag through all controls.
pub struct Client {
    pub scratch: Scratch,
    pub settings: Settings,
    pub anchor: PathBuf,
    pub dev: PathBuf,
    pub target: Target,
    pub deadline: Instant,
}

/// Terminal even on transport loss. A mutation may already have committed.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Transport(io::ErrorKind),
    Refused(Refusal),
    Invalid,
    Cancelled,
    Expired,
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Transport(e.kind())
    }
}

type Result<T> = std::result::Result<T, Error>;
const STEP: Duration = Duration::from_secs(2);

struct Private {
    pair: Pair,
    nonce: String,
    end: Instant,
}

/// The first answer and its only route. Controls consume the exchange, never
/// a caller-supplied token. Drop abandons (and reaps) without acknowledging.
#[must_use]
pub struct Exchange {
    client: Client,
    op: Operation,
    original: Hook,
    route: Route,
    reply: H,
    private: Option<Private>,
    /// When a wait for news ends. The daemon counts from the same start.
    news_by: Option<Instant>,
    /// Of the last poll, while that one is still to be followed by another.
    line: Option<socket::Line>,
}

fn active(cancelled: &AtomicBool, by: Instant) -> Result<()> {
    if cancelled.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    timely(by)
}

fn timely(by: Instant) -> Result<()> {
    if Instant::now() >= by {
        return Err(Error::Expired);
    }
    Ok(())
}

impl Client {
    /// Preflight, Leave or RecordWait. A stamp compares a committed observation;
    /// neither it nor eligibility is authority to launch or mutate.
    pub fn prelude(
        self,
        op: Operation,
        hook: Hook,
        cancelled: &AtomicBool,
    ) -> Result<(bool, Option<Stamp>)> {
        self.prelude_with(op, hook, cancelled, Self::start)
    }
    pub fn prelude_ready(
        self,
        op: Operation,
        hook: Hook,
        cancelled: &AtomicBool,
    ) -> Result<(bool, Option<Stamp>)> {
        self.prelude_with(op, hook, cancelled, Self::start_ready)
    }
    fn prelude_with(
        mut self,
        mut op: Operation,
        hook: Hook,
        cancelled: &AtomicBool,
        start: impl FnOnce(
            &mut Self,
            &mut Operation,
            &Hook,
            &AtomicBool,
        ) -> Result<(Reply, Option<Private>)>,
    ) -> Result<(bool, Option<Stamp>)> {
        if !matches!(
            op,
            Operation::Preflight
                | Operation::EnginePreflight(_)
                | Operation::Leave { .. }
                | Operation::RecordWait { .. }
        ) {
            return Err(Error::Invalid);
        }
        let (Reply::Prelude { eligible, stamp }, None) =
            start(&mut self, &mut op, &hook, cancelled)?
        else {
            return Err(Error::Invalid);
        };
        active(cancelled, self.deadline)?;
        Ok((eligible, stamp))
    }

    /// Supply the normalized Prepare (or paired PrepareKept) once. A missing
    /// engine targets a history book on Ready, an inherited pair on Absent.
    pub fn admit(
        self,
        engine: Option<String>,
        prior: Prior,
        hook: Hook,
        cancelled: &AtomicBool,
    ) -> Result<Exchange> {
        self.admit_with(engine, prior, hook, cancelled, Self::start)
    }

    // Separate entry so the shipping CLI never links the development child launcher.
    pub(super) fn admit_ready(
        self,
        engine: Option<String>,
        prior: Prior,
        hook: Hook,
        cancelled: &AtomicBool,
    ) -> Result<Exchange> {
        self.admit_with(engine, prior, hook, cancelled, Self::start_ready)
    }

    fn admit_with(
        mut self,
        engine: Option<String>,
        prior: Prior,
        hook: Hook,
        cancelled: &AtomicBool,
        start: impl FnOnce(
            &mut Self,
            &mut Operation,
            &Hook,
            &AtomicBool,
        ) -> Result<(Reply, Option<Private>)>,
    ) -> Result<Exchange> {
        let mut op = Operation::Admit { engine, prior };
        let (first, private) = start(&mut self, &mut op, &hook, cancelled)?;
        let Reply::Hook { route, reply } = first else {
            return Err(Error::Invalid);
        };
        self.opened(op, hook, route, reply, private)
            .received(cancelled)
    }

    fn opened(
        self,
        op: Operation,
        original: Hook,
        route: Route,
        reply: H,
        private: Option<Private>,
    ) -> Exchange {
        Exchange {
            news_by: controls::news_by(&original),
            client: self,
            op,
            original,
            route,
            reply,
            private,
            line: None,
        }
    }

    fn check(&self, hook: &Hook, cancelled: &AtomicBool) -> Result<Instant> {
        let end = self.deadline.min(Instant::now() + STEP);
        active(cancelled, end)?;
        self.scratch.validate_root(&self.anchor)?;
        self.scratch.validate_root(&self.settings.root)?;
        self.settings.check_size()?;
        hook.encode().map_err(|_| Error::Invalid)?;
        active(cancelled, end)?;
        Ok(end)
    }

    fn start_ready(
        &mut self,
        op: &mut Operation,
        hook: &Hook,
        cancelled: &AtomicBool,
    ) -> Result<(Reply, Option<Private>)> {
        let end = self.check(hook, cancelled)?;
        let Target::Ready(owner) = &self.target else {
            return Err(Error::Invalid);
        };
        if owner.lifecycle != socket::Lifecycle::Ready {
            return Err(Error::Invalid);
        }
        Ok((self.live(owner, op, hook, end)?, None))
    }

    fn start(
        &mut self,
        op: &mut Operation,
        hook: &Hook,
        cancelled: &AtomicBool,
    ) -> Result<(Reply, Option<Private>)> {
        match self.first(op, hook, cancelled)? {
            Break(outcome) => Ok(outcome),
            Continue(_) => Err(Error::Invalid),
        }
    }

    fn first(
        &mut self,
        op: &mut Operation,
        hook: &Hook,
        cancelled: &AtomicBool,
    ) -> Result<idle::First> {
        match &self.target {
            Target::Ready(_) => self.start_ready(op, hook, cancelled).map(Break),
            Target::Absent => {
                let end = self.check(hook, cancelled)?;
                let nonce = crate::primitives::random_hex()?;
                let request = self.request(op, hook);
                let packet = native::encode_request(&self.scratch, &nonce, &request, end)?;
                active(cancelled, end)?;
                let waiting = op.private_slow(hook);
                let (pair, body) = Pair::exchange(
                    &self.dev,
                    &self.scratch,
                    &self.anchor,
                    &nonce,
                    &packet,
                    if waiting { self.deadline } else { end },
                    waiting.then_some(cancelled),
                )?;
                let end = pair.deadline();
                if waiting
                    && let Operation::Admit {
                        prior: Prior::Expected(expected),
                        ..
                    } = op
                    && let Some((incarnation, resume)) =
                        native::SlowResume::decode(&nonce, expected, &body)?
                {
                    // Only a clean, explicit redirect after RecordWait can
                    // resume. Never rediscover or retry on transport loss.
                    pair.finish()?;
                    let end = self.check(hook, cancelled)?;
                    let owner = Pong {
                        version: crate::VERSION.into(),
                        clone_id: self.scratch.clone_id().into(),
                        incarnation,
                        lifecycle: socket::Lifecycle::Ready,
                    };
                    *op = Operation::ResumeSlow {
                        expected: expected.clone(),
                        resume,
                    };
                    let reply = self.live(&owner, op, hook, end)?;
                    self.target = Target::Ready(owner);
                    return Ok(Break((reply, None)));
                }
                if let Some(delay) = native::idle::decode(&nonce, &request, &body)? {
                    pair.finish()?;
                    timely(end)?;
                    return Ok(Continue(delay));
                }
                let outcome = native::decode_reply(&nonce, &request, &body)?;
                // Only a terminal held answer can keep the child across output.
                let held = match &outcome {
                    Ok(Reply::Hook {
                        reply:
                            H::Answer {
                                report: Some(_), ..
                            },
                        ..
                    }) => Some(Private { pair, nonce, end }),
                    _ => {
                        pair.finish()?;
                        None
                    }
                };
                timely(end)?;
                Ok(Break((outcome.map_err(Error::Refused)?, held)))
            }
        }
    }

    fn request(&self, op: &Operation, hook: &Hook) -> Request {
        Request::Native {
            settings: self.settings.clone(),
            op: op.clone(),
            hook: hook.clone(),
        }
    }

    fn live(&self, owner: &Pong, op: &Operation, hook: &Hook, end: Instant) -> Result<Reply> {
        let value = socket::call(&self.scratch, owner, &self.request(op, hook), end)?
            .map_err(Error::Refused)?;
        let reply = Reply::decode(op, hook, &value).map_err(|_| Error::Invalid)?;
        timely(end)?;
        Ok(reply)
    }
}
