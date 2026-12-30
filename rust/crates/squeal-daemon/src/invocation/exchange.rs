//! One route per invocation. No mutation retries. Only a provider can admit the
//! same request again: for a waiter, or when an engine took over the root.
use super::{Admission, Entry, Provider, native};
use crate::socket::native::{Prior, Route, Stamp};
use squeal_hooks::{
    Action, Answer, Event, Generation, Harness, Hook, Reply,
    shell::{Call, Fault},
};
use std::{
    ops::ControlFlow,
    path::Path,
    time::{Duration, Instant},
};

const MISS: Fault = Fault("hook unavailable");

/// The first answer and its only continuation. Not constructible by a provider
/// except through the validated request.
#[must_use]
pub struct Prepared {
    exchange: native::Exchange,
    pin: Option<Generation>,
}

pub(super) struct Report(Box<native::Exchange>);
impl Report {
    pub(super) fn vote(self, entry: &Entry, accepted: bool) -> Option<bool> {
        let accepted = accepted && entry.active(entry.deadline);
        self.0.verdict(accepted, entry.cancelled).ok()
    }
}

// Check the original decision family even after Poll. In particular a generic
// Context is not legal on a guarded Stop. Only a pinned Codex child suppresses
// nonblocking news while still owing the owner a verdict for departure.
fn valid(call: &Call, answer: &Answer, held: bool, pinned: bool) -> bool {
    use Answer::*;
    use Event::*;
    use Harness::*;
    match (call.event, answer) {
        (SubagentStop { fork: false, .. }, Silent) if held => call.harness == Codex && pinned,
        (_, Silent) => !held,
        (Wait { .. }, Wake(text)) => call.harness == ClaudeCode && (!held || !text.is_empty()),
        (Before { .. }, Deny(_)) => true,
        (
            Start { .. }
            | SubagentStart { .. }
            | Prompt { .. }
            | PreInvocation { .. }
            | PostToolBatch { .. }
            | PostToolUse,
            Context(_),
        ) => true,
        (Stop { guarded: false, .. } | SubagentStop { fork: false, .. }, Context(_)) => {
            call.harness == ClaudeCode
        }
        (
            Stop { guarded: false, .. }
            | SubagentStop { fork: false, .. }
            | StopSlow { guarded: false },
            Block(_),
        ) => matches!(call.harness, ClaudeCode | Codex),
        (Stop { guarded: false, .. } | StopSlow { guarded: false }, Continue(_)) => {
            call.harness == Antigravity
        }
        _ => false,
    }
}

type ResultPair = (Result<Answer, Fault>, Option<Report>);

pub(super) fn decide(
    provider: &mut dyn Provider,
    call: &Call,
    entry: &Entry,
    by: Instant,
) -> ResultPair {
    prepare(provider, call, entry, by).unwrap_or_else(|fault| (Err(fault), None))
}

// Like path.resolve before realpath in shared/deny.ts. The service alone
// follows symlinks and checks containment against the pinned registration.
fn resolve_before(event: &mut Event, provider: &dyn Provider) -> bool {
    if let Event::Before { cwd, .. } = event
        && let Some(relative) = cwd.as_str().map(Path::new).filter(|p| p.is_relative())
        && let Some(base) = provider.entry_cwd().filter(|p| p.is_absolute())
        && base.to_str().is_some_and(|s| !s.contains('\0'))
    {
        let resolved = squeal_store::layout::normalize(&base.join(relative));
        if let Some(path) = resolved.to_str() {
            *cwd = path.into();
            return true;
        }
    }
    false
}

fn prepare(
    provider: &mut dyn Provider,
    call: &Call,
    entry: &Entry,
    by: Instant,
) -> Result<ResultPair, Fault> {
    if !entry.active(by) {
        return Err(crate::invocation::missed(file!(), line!(), &""));
    }
    let mut hook = call.prepare(None, entry.started_ms, entry.process.clone());
    // Check the original spelling before normalization can erase invalid components.
    hook.encode().map_err(|_| Fault("invalid hook request"))?;
    let Action::Prepare(p) = &mut hook.action else {
        return Err(crate::invocation::missed(file!(), line!(), &""));
    };
    if resolve_before(&mut p.event, provider) {
        hook.encode().map_err(|_| Fault("invalid hook request"))?;
    }
    if !entry.active(by) {
        return Err(crate::invocation::missed(file!(), line!(), &""));
    }
    let request = Admission {
        call,
        entry,
        by,
        hook,
    };
    let waiter = matches!(call.event, Event::Wait { .. });
    let again = request.clone();
    let mut next = provider.prepare(request)?;
    let (exchange, pin) = loop {
        let Some(Prepared { exchange, pin }) = next else {
            return entry
                .active(by)
                .then_some((Ok(Answer::Silent), None))
                .ok_or_else(|| crate::invocation::missed(file!(), line!(), &"none"));
        };
        if !matches!(exchange.reply(), Reply::Pending { .. }) {
            if let Reply::Answer {
                answer: Answer::Wake(_),
                ..
            } = exchange.reply()
                && waiter
                && provider.went_on(call)
            {
                // Refused unprinted, so the news stays owed. A lost vote only
                // delays the next wake until the offer expires.
                let _ = exchange.refuse();
                next = provider.resume(again.clone())?;
                continue;
            }
            break (exchange, pin);
        }
        // A poll that an engine refused stays refused, except a waiter's.
        let resumes = waiter || !matches!(exchange.route(), Route::Engine(_));
        let polled = if provider.went_on(call) {
            exchange.cancel().and(Err(native::Error::Cancelled))
        } else {
            exchange.poll(entry.cancelled)
        };
        next = match polled {
            Ok(exchange) => Some(Prepared { exchange, pin }),
            // Invalid is a broken protocol, possibly an Answer. Never resume it.
            Err(error) if resumes && error != native::Error::Invalid && entry.active(by) => {
                provider.resume(again.clone())?
            }
            Err(_) => return Err(crate::invocation::missed(file!(), line!(), &"")),
        };
    };
    let Reply::Answer {
        generation,
        report,
        answer,
    } = exchange.reply().clone()
    else {
        return Err(crate::invocation::missed(file!(), line!(), &""));
    };
    if pin.is_some() && pin != generation {
        return Err(crate::invocation::missed(file!(), line!(), &""));
    }
    let ok = entry.active(by) && valid(call, &answer, report.is_some(), pin.is_some());
    let vote = if report.is_some() {
        Some(Report(Box::new(exchange)))
    } else {
        exchange.finish().map_err(|e| crate::invocation::missed(file!(), line!(), &e))?;
        None
    };
    Ok((ok.then_some(answer).ok_or_else(|| crate::invocation::missed(file!(), line!(), &"none")), vote))
}

impl Admission<'_> {
    fn pinned(self, generation: Option<Generation>, kept: bool) -> Hook {
        let Action::Prepare(mut p) = self.hook.action else {
            unreachable!()
        };
        p.generation = generation;
        let action = if kept {
            Action::PrepareKept(p)
        } else {
            Action::Prepare(p)
        };
        Hook {
            action,
            ..self.hook
        }
    }

    fn check_client(&self, client: &mut native::Client) -> Result<(), Fault> {
        if client.scratch.clone_id() != squeal_store::layout::clone_id_of(&self.call.at.common_dir)
            || client.settings.root.as_os_str() != Path::new(&self.call.at.root).as_os_str()
        {
            return Err(crate::invocation::missed(file!(), line!(), &""));
        }
        client.deadline = client.deadline.min(self.by);
        Ok(())
    }

    /// After a read-only hint and a second confirmed absence only. A delay
    /// has no owner. Reselect; never retry a refusal or a lost response.
    pub fn idle_step(
        &self,
        mut client: native::Client,
        expected: Stamp,
    ) -> Result<ControlFlow<Prepared, Duration>, Fault> {
        self.check_client(&mut client)?;
        let mut hook = self.hook.clone();
        let Action::Prepare(p) = &mut hook.action else {
            return Err(crate::invocation::missed(file!(), line!(), &""));
        };
        if hook.harness != Harness::ClaudeCode
            || hook.agent != "main"
            || !matches!(p.event, Event::Wait { .. })
        {
            return Err(crate::invocation::missed(file!(), line!(), &""));
        }
        let pin = Some(expected.generation.clone());
        p.generation = pin.clone();
        let step = client
            .idle_step(expected, hook, self.entry.cancelled)
            .map_err(|e| crate::invocation::missed(file!(), line!(), &e))?;
        Ok(step.map_break(|exchange| Prepared { exchange, pin }))
    }

    /// Pair an open with its exact generation. A marked child also has a pin
    /// even if the caller supplied it only in the Expected stamp.
    pub fn admit(
        self,
        client: native::Client,
        engine: Option<String>,
        prior: Prior,
        generation: Option<Generation>,
        kept: bool,
    ) -> Result<Prepared, Fault> {
        self.admit_with(
            client,
            engine,
            prior,
            generation,
            kept,
            native::Client::admit,
        )
    }

    /// Shipping hooks always address one pinned Ready daemon.
    pub fn admit_ready(
        self,
        client: native::Client,
        engine: Option<String>,
        prior: Prior,
        generation: Option<Generation>,
        kept: bool,
    ) -> Result<Prepared, Fault> {
        self.admit_with(
            client,
            engine,
            prior,
            generation,
            kept,
            native::Client::admit_ready,
        )
    }
    fn admit_with(
        self,
        mut client: native::Client,
        engine: Option<String>,
        prior: Prior,
        mut generation: Option<Generation>,
        kept: bool,
        admit: impl FnOnce(
            native::Client,
            Option<String>,
            Prior,
            Hook,
            &std::sync::atomic::AtomicBool,
        ) -> Result<native::Exchange, native::Error>,
    ) -> Result<Prepared, Fault> {
        self.check_client(&mut client)?;
        if let Prior::Expected(stamp) = &prior
            && stamp.leave.is_some()
        {
            generation.get_or_insert_with(|| stamp.generation.clone());
        }
        let cancelled = self.entry.cancelled;
        let hook = self.pinned(generation.clone(), kept);
        let exchange = admit(client, engine, prior, hook, cancelled).map_err(|e| crate::invocation::missed(file!(), line!(), &e))?;
        Ok(Prepared {
            exchange,
            pin: generation,
        })
    }
}
