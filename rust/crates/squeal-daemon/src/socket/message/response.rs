use super::{Request, flag, invalid};
use crate::socket::{Refusal, Reply};
use squeal_hooks::{Action, Generation, Lifecycle, LifecycleReply, Reply as HookReply, WaitId};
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

// Keep only the route and any control pin while the handler owns the request.
// A poll doesn't carry the original event. Its answer family is the adapter's check.
pub(in crate::socket) enum Expected {
    Service,
    Prepare(Option<Generation>),
    Poll(WaitId),
    Control(Action),
    Open,
    End,
}

impl Expected {
    pub fn for_request(request: &Request) -> Self {
        match request {
            Request::Hook { hook, .. } => match &hook.action {
                Action::Prepare(p) => Self::Prepare(p.generation.clone()),
                Action::Poll(id) => Self::Poll(id.clone()),
                action => Self::Control(action.clone()),
            },
            Request::HookLifecycle { hook, .. } => match hook.action {
                Lifecycle::Open { .. } => Self::Open,
                _ => Self::End,
            },
            _ => Self::Service,
        }
    }

    pub fn validate(&self, value: &Value) -> Result<(), Refusal> {
        let valid = match self {
            Self::Service => true,
            Self::Open | Self::End => match LifecycleReply::decode(value)? {
                LifecycleReply::Miss => true,
                LifecycleReply::Opened(_) => matches!(self, Self::Open),
                LifecycleReply::Ended(_) => matches!(self, Self::End),
            },
            _ => match HookReply::decode(value)? {
                HookReply::Miss => true,
                HookReply::Pending { wait, .. } => match self {
                    Self::Prepare(_) => true,
                    Self::Poll(id) => *id != wait,
                    _ => false,
                },
                HookReply::Answer { generation, .. } => match self {
                    Self::Prepare(Some(pin)) => generation.as_ref() == Some(pin),
                    Self::Prepare(None) | Self::Poll(_) => true,
                    _ => false,
                },
                ack => matches!(self, Self::Control(action) if ack.matches_control(action)),
            },
        };
        valid.then_some(()).ok_or(Refusal::Invalid)
    }
}
