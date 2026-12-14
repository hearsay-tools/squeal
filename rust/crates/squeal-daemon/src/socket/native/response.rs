mod route;

use super::{Operation, Prior, Stamp, hex, history};
use crate::socket::Refusal::{self, Invalid};
use squeal_hooks::{Action, Answer, Event, Generation, Harness, Hook, Reply as HookReply};
use squeal_json::{Value, array, object};

#[derive(Clone, PartialEq, Eq)]
pub enum Route {
    /// An unfinished observation on this Ready service, not a history lease.
    Unbound,
    Engine(String),
    History(String),
    Private,
}

#[derive(Clone, PartialEq)]
pub enum Reply {
    /// Whether launch is eligible, not proof of death or validation.
    Prelude {
        eligible: bool,
        stamp: Option<Stamp>,
    },
    Hook {
        route: Route,
        reply: HookReply,
    },
}

impl Reply {
    /// Live service success object. Inherited pairs use `encode_reply` instead.
    pub fn encode(&self, op: &Operation, hook: &Hook) -> Result<Value, Refusal> {
        Expected::live(op, hook)?.encode(self)
    }

    pub fn decode(op: &Operation, hook: &Hook, value: &Value) -> Result<Self, Refusal> {
        Expected::live(op, hook)?.decode(value)
    }
}

// Keep only the checks needed after dispatch, not settings, process or tool data.
pub(in crate::socket) struct Expected {
    op: Operation,
    harness: Harness,
    main: bool,
    pin: Option<Generation>,
    family: Family,
    first_fast: bool,
    suppressed_child: bool,
    private: bool,
}

enum Family {
    Context,
    Kept,
    Before,
    Fast,
    Slow,
    Wait,
    Silent,
    Control(Action),
}

impl Family {
    fn accepts(&self, request: &Expected, answer: &Answer, held: bool) -> bool {
        use Harness::*;
        let host = request.harness;
        match answer {
            Answer::Silent => !held || request.suppressed_child,
            Answer::Context(_) => {
                matches!(self, Self::Context)
                    || matches!(self, Self::Kept) && !held
                    || matches!(self, Self::Fast) && host == ClaudeCode
            }
            Answer::Deny(_) => matches!(self, Self::Before),
            Answer::Block(_) => matches!(self, Self::Fast | Self::Slow) && host != Antigravity,
            Answer::Continue(_) => matches!(self, Self::Fast | Self::Slow) && host == Antigravity,
            Answer::Wake(text) => {
                host == ClaudeCode && matches!(self, Self::Wait) && (!held || !text.is_empty())
            }
            _ => false,
        }
    }
}

impl Expected {
    fn live(op: &Operation, hook: &Hook) -> Result<Self, Refusal> {
        if !op.valid_for(hook) || matches!(op, Operation::PrivateVerdict) {
            return Err(Invalid);
        }
        Ok(Self::new(op, hook, false))
    }

    pub(in crate::socket) fn new(op: &Operation, hook: &Hook, private: bool) -> Self {
        let mut pin = None;
        let family = match &hook.action {
            Action::PrepareKept(p) => {
                pin = p.generation.clone();
                Family::Kept
            }
            Action::Prepare(p) | Action::PrepareHanded(p) => {
                pin = p.generation.clone();
                match p.event {
                    Event::Start { .. }
                    | Event::SubagentStart { .. }
                    | Event::Prompt { .. }
                    | Event::PreInvocation { .. }
                    | Event::PostToolBatch { .. }
                    | Event::PostToolUse => Family::Context,
                    Event::Before { .. } => Family::Before,
                    Event::Stop { guarded: false, .. }
                    | Event::SubagentStop { fork: false, .. } => Family::Fast,
                    Event::StopSlow { guarded: false } => Family::Slow,
                    Event::Wait { .. } => Family::Wait,
                    _ => Family::Silent,
                }
            }
            action => Family::Control(action.clone()),
        };
        Self {
            op: op.clone(),
            harness: hook.harness,
            main: hook.agent == "main",
            pin,
            family,
            first_fast: !private && Self::first_fast(op, hook),
            // Poll only carries identity. The caller must revalidate against
            // the original marked admission (including its generation).
            suppressed_child: hook.harness == Harness::Codex
                && hook.agent != "main"
                && match &hook.action {
                    Action::Prepare(p) => {
                        matches!(p.event, Event::SubagentStop { fork: false, .. })
                    }
                    Action::Poll(_) => true,
                    _ => false,
                },
            private,
        }
    }

    fn tag(&self) -> &'static str {
        match self.op {
            Operation::Preflight | Operation::EnginePreflight(_) => "preflight",
            Operation::Leave { .. } => "leave",
            Operation::RecordWait { .. } => "recordWait",
            Operation::Admit { .. } => "admit",
            Operation::ResumeSlow { .. } => "resumeSlow",
            Operation::Observe => "observe",
            Operation::Control { .. } => "control",
            Operation::PrivateVerdict => "privateVerdict",
        }
    }

    pub(super) fn encode(&self, reply: &Reply) -> Result<Value, Refusal> {
        let fields = match reply {
            Reply::Prelude { eligible, stamp } => {
                array![self.tag(), *eligible, stamp.as_ref().map(Stamp::value)]
            }
            Reply::Hook { route, reply } => {
                let target = match route {
                    Route::Engine(id) if hex(id) => id.as_str(),
                    Route::History(id) if history(id) => id.as_str(),
                    Route::Private => "private",
                    Route::Unbound => "unbound",
                    _ => return Err(Invalid),
                };
                array![self.tag(), target, reply.encode()?]
            }
        };
        let value = object! {"native" => fields};
        self.decode(&value)?;
        Ok(value)
    }

    pub(in crate::socket) fn decode(&self, value: &Value) -> Result<Reply, Refusal> {
        if value.as_object().is_none_or(|o| o.len() != 1) {
            return Err(Invalid);
        }
        let [tag, target, payload] = value["native"].as_array().ok_or(Invalid)?.as_slice() else {
            return Err(Invalid);
        };
        if *tag != self.tag() {
            return Err(Invalid);
        }
        match &self.op {
            Operation::Preflight
            | Operation::EnginePreflight(_)
            | Operation::Leave { .. }
            | Operation::RecordWait { .. } => {
                let eligible = target.as_bool().ok_or(Invalid)?;
                let stamp = if payload.is_null() {
                    None
                } else {
                    Some(Stamp::read(payload).ok_or(Invalid)?)
                };
                if eligible && self.op != Operation::Preflight {
                    return Err(Invalid);
                }
                match (&self.op, &stamp) {
                    (Operation::Preflight | Operation::EnginePreflight(_), s)
                        if s.as_ref().is_none_or(|s| s.leave.is_none()) => {}
                    (
                        Operation::Leave { expected, .. } | Operation::RecordWait { expected, .. },
                        Some(s),
                    ) if s.generation == expected.generation
                        && s.turn == expected.turn
                        && s.leave.is_some() == matches!(self.op, Operation::Leave { .. }) => {}
                    _ => return Err(Invalid),
                }
                Ok(Reply::Prelude { eligible, stamp })
            }
            _ => {
                let id = target.as_str().ok_or(Invalid)?;
                let reply = HookReply::decode(payload)?;
                let route = self.route(id, &reply)?;
                if !self.accepts(&route, &reply) {
                    return Err(Invalid);
                }
                Ok(Reply::Hook { route, reply })
            }
        }
    }

    fn accepts(&self, route: &Route, reply: &HookReply) -> bool {
        // A first Fast opens and decides together, without a receipt. Reapply
        // this check to Observe replies with the original Prepare in into_poll.
        if self.first_fast
            && matches!(route, Route::History(_))
            && !matches!(
                reply,
                HookReply::Answer {
                    generation: Some(_),
                    report: None,
                    ..
                }
            )
        {
            return false;
        }
        if matches!(reply, HookReply::Miss) {
            return true;
        }
        if let Family::Control(action) = &self.family {
            let Action::Poll(old) = action else {
                return reply.matches_control(action);
            };
            // No event on a poll. The caller still checks the original family and pin.
            return match reply {
                HookReply::Pending { wait, .. } => old != wait,
                HookReply::Answer { answer, report, .. } => {
                    let families: &[Family] = match (&self.op, route) {
                        (Operation::Observe, Route::Engine(_)) => &[Family::Slow, Family::Wait],
                        (Operation::Observe, _) if !self.main => &[Family::Fast],
                        _ => &[Family::Fast, Family::Slow, Family::Wait],
                    };
                    families
                        .iter()
                        .any(|f| f.accepts(self, answer, report.is_some()))
                }
                _ => false,
            };
        }
        let prior = match &self.op {
            Operation::Admit { prior, .. } => prior,
            Operation::ResumeSlow { expected, .. } => &Prior::Expected(expected.clone()),
            _ => return false,
        };
        match reply {
            HookReply::Pending { .. } => {
                !self.private && matches!(self.family, Family::Fast | Family::Slow | Family::Wait)
            }
            HookReply::Answer {
                generation,
                report,
                answer,
            } => {
                if !self.family.accepts(self, answer, report.is_some()) {
                    return false;
                }
                if let Some(pin) = &self.pin {
                    return generation.as_ref() == Some(pin);
                }
                // Only an unpaired prompt or tool can replace a still-owed generation.
                match prior {
                    Prior::Expected(s) => {
                        generation.as_ref() == Some(&s.generation)
                            || matches!(self.family, Family::Context)
                                && report.is_some()
                                && matches!(answer, Answer::Context(text) if !text.is_empty())
                    }
                    Prior::Missing => true,
                    Prior::Paired => false,
                }
            }
            _ => false,
        }
    }
}
