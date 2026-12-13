use super::{Request, flag, invalid, transfer};
use crate::observer_proof::Opening;
use crate::socket::{Refusal, Reply, native};
use squeal_hooks::{
    Action, Answer, Event, Generation, Harness, Lifecycle, LifecycleReply, PiRegistration,
    Reply as HookReply, WaitId,
};
use squeal_json::{Value, array};
use std::io;

const REFUSALS: [Refusal; 7] = [
    Refusal::Busy,
    Refusal::Unavailable,
    Refusal::Invalid,
    Refusal::NotRegistered,
    Refusal::Conflict,
    Refusal::TooLarge,
    Refusal::Failed,
];

pub(in crate::socket) fn response(inc: &str, reply: Reply) -> Value {
    match reply {
        Ok(obj @ Value::Object(_)) => array![1, inc, true, obj],
        Ok(_) => response(inc, Err(Refusal::Failed)),
        Err(reason) => array![1, inc, false, reason as i64],
    }
}

pub(in crate::socket) fn reply(token: &str, value: Value) -> io::Result<Reply> {
    let Value::Array(values) = value else {
        return Err(invalid());
    };
    let [v, inc, ok, data]: [Value; 4] = values.try_into().map_err(|_| invalid())?;
    if v != 1 || inc != token {
        return Err(invalid());
    }
    match (flag(&ok)?, data) {
        (true, obj @ Value::Object(_)) => Ok(Ok(obj)),
        (false, Value::Int(code)) => Ok(Err(*REFUSALS
            .iter()
            .find(|r| **r as i64 == code)
            .ok_or_else(invalid)?)),
        _ => Err(invalid()),
    }
}

impl From<squeal_hooks::Error> for Refusal {
    fn from(error: squeal_hooks::Error) -> Self {
        match error {
            squeal_hooks::Error::Invalid => Self::Invalid,
            squeal_hooks::Error::TooLarge => Self::TooLarge,
        }
    }
}

// Remember only the eligible family, without cloning tool data.
#[derive(Clone, Copy)]
pub(in crate::socket) enum Renewal {
    Run,
    Text,
    Delta,
}

impl Renewal {
    fn for_event(harness: Harness, event: &Event) -> Option<Self> {
        match (harness, event) {
            (Harness::Pi, Event::Run) => Some(Self::Run),
            (Harness::Pi, Event::Boundary { .. }) => Some(Self::Text),
            (Harness::OpenCode, Event::Prompt { interactive: true } | Event::After { .. }) => {
                Some(Self::Delta)
            }
            _ => None,
        }
    }

    fn accepts(self, answer: &Answer) -> bool {
        matches!(
            (self, answer),
            (Self::Run, Answer::Run { .. })
                | (Self::Text, Answer::Text(_))
                | (Self::Delta, Answer::Delta { .. })
        )
    }
}

// Keep only the route and pins while the handler owns the request.
// A poll doesn't carry the original event. Its answer family is the adapter's check.
pub(in crate::socket) enum Expected {
    Service,
    Native(native::Expected),
    Echo(Opening),
    Finish,
    InvalidFinish,
    Prepare {
        pin: Option<Generation>,
        harness: Harness,
        exclude_header: bool,
        renewal: Option<Renewal>,
    },
    Poll(WaitId, Harness),
    Control(Action),
    Open {
        allows_kept: bool,
    },
    End,
}

impl Expected {
    pub fn for_request(request: &Request) -> Self {
        match request {
            Request::Transfer(transfer::Incoming(result)) => match result {
                Ok(transfer::Message::Open(o)) => Self::Echo(o.opening),
                Ok(transfer::Message::Finish(_)) => Self::Finish,
                Err(_) => Self::InvalidFinish,
            },
            Request::Native { op, hook, .. } => {
                Self::Native(native::Expected::new(op, hook, false))
            }
            Request::Hook { hook, .. } => match &hook.action {
                Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p) => {
                    Self::Prepare {
                        pin: p.generation.clone(),
                        harness: hook.harness,
                        renewal: Renewal::for_event(hook.harness, &p.event),
                        exclude_header: !matches!(hook.action, Action::Prepare(_)),
                    }
                }
                Action::Poll(id) => Self::Poll(id.clone(), hook.harness),
                action => Self::Control(action.clone()),
            },
            Request::HookOpen { hook, .. } | Request::HookLifecycle { hook, .. } => {
                match hook.action {
                    Lifecycle::Open { .. } => Self::Open {
                        allows_kept: hook.allows_kept(),
                    },
                    _ => Self::End,
                }
            }
            _ => Self::Service,
        }
    }

    fn answer(&self, generation: Option<&Generation>, evidence: Option<PiRegistration>) -> bool {
        let harness = match self {
            Self::Prepare {
                pin,
                harness,
                exclude_header,
                ..
            } => {
                if pin.is_some() && pin.as_ref() != generation {
                    return false;
                }
                if *exclude_header && evidence == Some(PiRegistration::Included) {
                    return false;
                }
                harness
            }
            Self::Poll(_, harness) => harness,
            _ => return false,
        };
        evidence.is_none() || *harness == Harness::Pi
    }

    pub fn validate(&self, value: &Value) -> Result<(), Refusal> {
        let valid = match self {
            Self::Service => true,
            Self::Echo(opening) => transfer::read_echo(value).is_ok_and(|e| e.opening == *opening),
            Self::Finish => return transfer::check_finish(value),
            Self::InvalidFinish => false,
            Self::Native(expected) => return expected.decode(value).map(|_| ()),
            Self::Open { .. } | Self::End => match LifecycleReply::decode(value)? {
                LifecycleReply::Miss => true,
                LifecycleReply::Opened(_) => matches!(self, Self::Open { .. }),
                LifecycleReply::Kept(_) => matches!(self, Self::Open { allows_kept: true }),
                LifecycleReply::Ended(_) => matches!(self, Self::End),
            },
            _ => match HookReply::decode(value)? {
                HookReply::Miss => true,
                HookReply::Pending { wait, .. } => match self {
                    Self::Prepare { .. } => true,
                    Self::Poll(id, _) => *id != wait,
                    _ => false,
                },
                HookReply::Renewed { prior, answer, .. } => matches!(self,
                    Self::Prepare { pin: Some(pin), exclude_header: false, renewal: Some(family), .. }
                    if *pin == prior && family.accepts(&answer)),
                HookReply::Answer { generation, .. } => self.answer(generation.as_ref(), None),
                HookReply::PiAnswer {
                    generation,
                    registration,
                    ..
                } => self.answer(Some(&generation), Some(registration)),
                ack => matches!(self, Self::Control(action) if ack.matches_control(action)),
            },
        };
        valid.then_some(()).ok_or(Refusal::Invalid)
    }
}
