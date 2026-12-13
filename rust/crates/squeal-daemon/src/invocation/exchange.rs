//! One route per invocation. No mutation retries.
use super::{Admission, Binding, Entry, Provider, native};
use crate::socket::{
    self, Request,
    native::{Prior, Stamp},
};
use squeal_hooks::{
    Action, Answer, Event, Generation, Harness, Hook, Reply, ReportId, WaitId,
    shell::{Call, Fault},
};
use std::{
    ops::ControlFlow,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const MISS: Fault = Fault("hook unavailable");
const STEP: Duration = Duration::from_secs(2);

struct Client {
    binding: Binding,
    root: PathBuf,
    identity: Hook<()>,
}

impl Client {
    fn send(&self, action: Action, by: Instant) -> Result<Reply, Fault> {
        let end = by.min(Instant::now() + STEP);
        if Instant::now() >= end {
            return Err(MISS);
        }
        let b = &self.binding;
        b.scratch.validate_root(&self.root).map_err(|_| MISS)?;
        let request = Request::Hook {
            root: self.root.clone(),
            registration: b.registration.clone(),
            hook: Hook {
                harness: self.identity.harness,
                session: self.identity.session.clone(),
                agent: self.identity.agent.clone(),
                action,
            },
        };
        let value = socket::call(&b.scratch, &b.owner, &request, end)
            .map_err(|_| MISS)?
            .map_err(|_| MISS)?;
        Reply::decode(&value).map_err(|_| MISS)
    }

    fn poll(&self, wait: WaitId, delay: u32, entry: &Entry, by: Instant) -> Result<Reply, Fault> {
        let due = Instant::now() + Duration::from_millis(delay.into());
        while entry.active(by) && due < by {
            let remaining = due.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                let next = self.send(Action::Poll(wait.clone()), by);
                match &next {
                    Ok(Reply::Pending { wait: id, .. }) if *id == wait => break,
                    Err(_) | Ok(Reply::Miss) => break,
                    _ => return next,
                }
            }
            thread::sleep(remaining.min(Duration::from_millis(25)));
        }
        // Cancel only the last known ID. A lost reply might have rotated it;
        // in that case only expiry can release the successor.
        if Instant::now() < by {
            let _ = self.send(
                Action::Cancel(wait),
                by.min(Instant::now() + Duration::from_millis(100)),
            );
        }
        Err(MISS)
    }
}

/// The first answer and its only continuation. Not constructible by a provider
/// except through the validated request.
#[must_use]
pub struct Prepared {
    route: Route,
    reply: Reply,
    pin: Option<Generation>,
}

enum Route {
    Legacy(Box<Client>),
    Native(Box<native::Exchange>),
}

impl Route {
    fn native(exchange: native::Exchange) -> (Self, Reply) {
        let reply = exchange.reply().clone();
        (Self::Native(Box::new(exchange)), reply)
    }
}

pub(super) struct Report(Route, ReportId);
impl Report {
    pub(super) fn vote(self, entry: &Entry, accepted: bool) -> Option<bool> {
        let accepted = accepted && entry.active(entry.deadline);
        let client = match self.0 {
            Route::Native(exchange) => return exchange.verdict(accepted, entry.cancelled).ok(),
            Route::Legacy(client) => client,
        };
        let action = Action::Verdict {
            report: self.1,
            accepted,
        };
        let reply = client.send(action.clone(), entry.deadline).ok()?;
        reply.matches_control(&action).then_some(accepted)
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
        return Err(MISS);
    }
    let mut hook = call.prepare(None, entry.started_ms, entry.process.clone());
    // Check the original spelling before normalization can erase invalid components.
    hook.encode().map_err(|_| Fault("invalid hook request"))?;
    let Action::Prepare(p) = &mut hook.action else {
        return Err(MISS);
    };
    if resolve_before(&mut p.event, provider) {
        hook.encode().map_err(|_| Fault("invalid hook request"))?;
    }
    if !entry.active(by) {
        return Err(MISS);
    }
    let request = Admission {
        call,
        entry,
        by,
        hook,
    };
    let Some(Prepared {
        mut route,
        mut reply,
        pin,
    }) = provider.prepare(request)?
    else {
        return entry
            .active(by)
            .then_some((Ok(Answer::Silent), None))
            .ok_or(MISS);
    };
    while let Reply::Pending { wait, retry_ms } = reply {
        (route, reply) = match route {
            Route::Legacy(client) => {
                let next = client.poll(wait, retry_ms, entry, by)?;
                (Route::Legacy(client), next)
            }
            Route::Native(exchange) => {
                Route::native(exchange.poll(entry.cancelled).map_err(|_| MISS)?)
            }
        };
    }
    let Reply::Answer {
        generation,
        report,
        answer,
    } = reply
    else {
        return Err(MISS);
    };
    if pin.is_some() && pin != generation {
        return Err(MISS);
    }
    let ok = entry.active(by) && valid(call, &answer, report.is_some(), pin.is_some());
    let vote = match report {
        Some(id) => Some(Report(route, id)),
        None => {
            if let Route::Native(exchange) = route {
                exchange.finish().map_err(|_| MISS)?;
            }
            None
        }
    };
    Ok((ok.then_some(answer).ok_or(MISS), vote))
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

    /// Existing engine binding for a legacy event. Consumes this admission,
    /// with the same clone, deadline and reply checks as default prepare.
    pub fn legacy(self, binding: Binding) -> Result<Prepared, Fault> {
        if !self.entry.active(self.by)
            || binding.owner.lifecycle != socket::Lifecycle::Ready
            || binding.scratch.clone_id()
                != squeal_store::layout::clone_id_of(&self.call.at.common_dir)
        {
            return Err(MISS);
        }
        let root = self.call.at.root.clone().into();
        let by = self.by;
        let pin = binding.generation.clone();
        let hook = self.pinned(pin.clone(), binding.kept);
        let client = Box::new(Client {
            binding,
            root,
            identity: Hook {
                harness: hook.harness,
                session: hook.session,
                agent: hook.agent,
                action: (),
            },
        });
        let reply = client.send(hook.action, by)?;
        Ok(Prepared {
            route: Route::Legacy(client),
            reply,
            pin,
        })
    }

    fn check_client(&self, client: &mut native::Client) -> Result<(), Fault> {
        if client.scratch.clone_id() != squeal_store::layout::clone_id_of(&self.call.at.common_dir)
            || client.settings.root.as_os_str() != Path::new(&self.call.at.root).as_os_str()
        {
            return Err(MISS);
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
            return Err(MISS);
        };
        if hook.harness != Harness::ClaudeCode
            || hook.agent != "main"
            || !matches!(p.event, Event::Wait { .. })
        {
            return Err(MISS);
        }
        let pin = Some(expected.generation.clone());
        p.generation = pin.clone();
        let step = client
            .idle_step(expected, hook, self.entry.cancelled)
            .map_err(|_| MISS)?;
        Ok(step.map_break(|exchange| {
            let (route, reply) = Route::native(exchange);
            Prepared { route, reply, pin }
        }))
    }

    /// Pair an open with its exact generation. A marked child also has a pin
    /// even if the caller supplied it only in the Expected stamp.
    pub fn admit(
        self,
        mut client: native::Client,
        engine: Option<String>,
        prior: Prior,
        mut generation: Option<Generation>,
        kept: bool,
    ) -> Result<Prepared, Fault> {
        self.check_client(&mut client)?;
        if let Prior::Expected(stamp) = &prior
            && stamp.leave.is_some()
        {
            generation.get_or_insert_with(|| stamp.generation.clone());
        }
        let cancelled = self.entry.cancelled;
        let hook = self.pinned(generation.clone(), kept);
        let exchange = client
            .admit(engine, prior, hook, cancelled)
            .map_err(|_| MISS)?;
        let (route, reply) = Route::native(exchange);
        Ok(Prepared {
            route,
            reply,
            pin: generation,
        })
    }
}
