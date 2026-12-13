//! One binding per invocation, one connection per operation. No mutation retries.
use super::{Binding, Entry, Provider};
use crate::socket::{self, Request};
use squeal_hooks::{
    Action, Answer, Event, Harness, Hook, Reply, ReportId, WaitId,
    shell::{Call, Fault},
};
use std::{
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

pub(super) struct Report(Client, ReportId);
impl Report {
    pub(super) fn vote(self, entry: &Entry, accepted: bool) -> Option<bool> {
        let accepted = accepted && entry.active(entry.deadline);
        let action = Action::Verdict {
            report: self.1,
            accepted,
        };
        let reply = self.0.send(action.clone(), entry.deadline).ok()?;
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
fn resolve_before(event: &mut Event, provider: &dyn Provider) {
    if let Event::Before { cwd, .. } = event
        && let Some(relative) = cwd.as_str().map(Path::new).filter(|p| p.is_relative())
        && let Some(base) = provider.entry_cwd().filter(|p| p.is_absolute())
        && base.to_str().is_some_and(|s| !s.contains('\0'))
    {
        let resolved = squeal_store::layout::normalize(&base.join(relative));
        if let Some(path) = resolved.to_str() {
            *cwd = path.into();
        }
    }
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
    let hook = call.prepare(None, entry.started_ms, entry.process.clone());
    // Check the original spelling before normalization can erase invalid components.
    hook.encode().map_err(|_| Fault("invalid hook request"))?;
    let Action::Prepare(mut p) = hook.action else {
        return Err(MISS);
    };
    resolve_before(&mut p.event, provider);
    if !entry.active(by) {
        return Err(MISS);
    }
    let binding = provider.connect(call, entry, by)?;
    if !entry.active(by) {
        return Err(MISS);
    }
    let Some(binding) = binding else {
        return Ok((Ok(Answer::Silent), None));
    };
    if binding.owner.lifecycle != socket::Lifecycle::Ready
        || binding.scratch.clone_id() != squeal_store::layout::clone_id_of(&call.at.common_dir)
    {
        return Err(MISS);
    }
    p.generation = binding.generation.clone(); // final size and pin checked again by socket::call
    let client = Client {
        binding,
        root: call.at.root.clone().into(),
        identity: Hook {
            harness: hook.harness,
            session: hook.session,
            agent: hook.agent,
            action: (),
        },
    };
    let action = if client.binding.kept {
        Action::PrepareKept(p)
    } else {
        Action::Prepare(p)
    };
    let mut reply = client.send(action, by)?;
    loop {
        match reply {
            Reply::Pending { wait, retry_ms } => reply = client.poll(wait, retry_ms, entry, by)?,
            Reply::Answer {
                generation,
                report,
                answer,
            } => {
                let pin = client.binding.generation.as_ref();
                if pin.is_some() && pin != generation.as_ref() {
                    return Err(MISS);
                }
                let ok = entry.active(by) && valid(call, &answer, report.is_some(), pin.is_some());
                return Ok((
                    ok.then_some(answer).ok_or(MISS),
                    report.map(|id| Report(client, id)),
                ));
            }
            _ => return Err(MISS),
        }
    }
}
