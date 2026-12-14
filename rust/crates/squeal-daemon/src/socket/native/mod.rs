//! Tag 12. Settings and stamps are comparison inputs, never proof of a consumer,
//! a live engine or permission to write. The owner must compare under exclusion.
mod frames;
pub(crate) mod idle;
mod response;
mod resume;
pub use frames::{decode_reply, decode_request, encode_reply, encode_request};
pub(super) use response::Expected;
pub use response::{Reply, Route};
pub use resume::SlowResume;

use super::invalid;
use squeal_hooks::{Action, Event, Generation, Harness, Hook};
use squeal_json::{MAX_SAFE_INTEGER, Value, array};
use std::io;

#[derive(Clone, PartialEq, Eq)]
pub enum Operation {
    /// Requires an absent engine (including on an inherited pair).
    Preflight,
    EnginePreflight(String),
    Leave {
        engine: Option<String>,
        expected: Stamp,
    },
    RecordWait {
        engine: Option<String>,
        expected: Stamp,
    },
    /// None requires actual engine absence, not a failed lookup or stale Stats.
    Admit {
        engine: Option<String>,
        prior: Prior,
    },
    /// First Ready only. The private pair already recorded this wait.
    ResumeSlow {
        expected: Stamp,
        resume: SlowResume,
    },
    /// Poll or cancel an unbound wait on the issuing Ready service.
    Observe,
    /// History only. Engine controls stay on tag 9.
    Control {
        epoch: String,
    },
    /// Same inherited pair only, never on a service socket.
    PrivateVerdict,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Prior {
    Missing,
    /// Paired with tag 11 Opened/Kept. The inner Prepare carries its exact g.
    Paired,
    Expected(Stamp),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Stamp {
    pub generation: Generation,
    pub turn: u64,
    pub leave: Option<Leave>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Leave {
    pub at: i64,
    pub nonce: String,
}

pub(super) fn hex(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
pub(super) fn history(s: &str) -> bool {
    s.strip_prefix('h').is_some_and(hex)
}

impl Stamp {
    pub(super) fn value(&self) -> Value {
        let leave = self.leave.as_ref().map(|l| array![l.at, &l.nonce]);
        array![&self.generation.0, self.turn.to_string(), leave]
    }

    pub(super) fn read(value: &Value) -> Option<Self> {
        let [generation, turn, leave] = value.as_array()?.as_slice() else {
            return None;
        };
        let generation = generation.as_str()?;
        let digits = turn.as_str()?;
        if !hex(generation.strip_prefix('g')?) || digits.len() > 20 {
            return None;
        }
        let turn = digits.parse::<u64>().ok()?;
        if turn.to_string() != digits {
            return None;
        }
        let leave = if leave.is_null() {
            None
        } else {
            let [at, nonce] = leave.as_array()?.as_slice() else {
                return None;
            };
            Some(Leave {
                at: at.as_i64().filter(|n| (0..=MAX_SAFE_INTEGER).contains(n))?,
                nonce: nonce.as_str().filter(|s| hex(s))?.into(),
            })
        };
        Some(Self {
            generation: Generation(generation.into()),
            turn,
            leave,
        })
    }
}

impl Prior {
    fn read(v: &Value) -> Option<Self> {
        match v.as_str() {
            Some("missing") => Some(Self::Missing),
            Some("paired") => Some(Self::Paired),
            _ => Stamp::read(v).map(Self::Expected),
        }
    }

    fn value(&self) -> Value {
        match self {
            Self::Missing => "missing".into(),
            Self::Paired => "paired".into(),
            Self::Expected(stamp) => stamp.value(),
        }
    }

    fn accepts(&self, action: &Action) -> bool {
        use Event::*;
        let p = match action {
            Action::Prepare(p) => p,
            // H has already checked main compact/reload, harness and g.
            Action::PrepareKept(_) => return matches!(self, Self::Paired),
            _ => return false,
        };
        if matches!(self, Self::Paired) {
            return p.generation.is_some()
                && matches!(
                    p.event,
                    Start { .. }
                        | SubagentStart { .. }
                        | Prompt { interactive: true }
                        | PreInvocation { first: true }
                );
        }
        if matches!(p.event, Start { .. } | SubagentStart { .. }) {
            return false;
        }
        let child = matches!(p.event, SubagentStop { fork: false, .. });
        match self {
            Self::Expected(stamp) => {
                stamp.leave.is_some() == child
                    && p.generation.as_ref().is_none_or(|g| {
                        *g == stamp.generation && (child || matches!(p.event, Wait { .. }))
                    })
            }
            Self::Missing => {
                p.generation.is_none() && !child && !matches!(p.event, StopSlow { guarded: false })
            }
            Self::Paired => unreachable!(),
        }
    }
}

fn engine_id(value: &Value, private: bool) -> io::Result<Option<String>> {
    match value {
        Value::Null => Ok(None),
        _ => value
            .as_str()
            .filter(|s| !private && hex(s))
            .map(|s| Some(s.into()))
            .ok_or_else(invalid),
    }
}

impl Operation {
    pub(crate) fn private_slow(&self, hook: &Hook) -> bool {
        matches!(
            self,
            Self::Admit {
                engine: None,
                prior: Prior::Expected(_)
            }
        ) && matches!(&hook.action, Action::Prepare(p) if matches!(p.event, Event::StopSlow {guarded: false}))
    }

    /// None requires absence. Never select a different engine at dispatch.
    pub fn preflight(engine: Option<String>) -> Self {
        engine.map_or(Self::Preflight, Self::EnginePreflight)
    }

    pub(crate) fn engine(&self) -> Option<&str> {
        match self {
            Self::EnginePreflight(id) => Some(id),
            Self::Leave { engine, .. }
            | Self::RecordWait { engine, .. }
            | Self::Admit { engine, .. } => engine.as_deref(),
            _ => None,
        }
    }

    pub(in crate::socket) fn encode(&self, hook: &Hook) -> io::Result<Value> {
        let h = hook.encode().map_err(|_| invalid())?;
        Ok(match self {
            Self::Preflight | Self::EnginePreflight(_) => array!["preflight", self.engine(), h],
            Self::Leave { engine, expected } => {
                array!["leave", engine.as_ref(), expected.value(), h]
            }
            Self::RecordWait { engine, expected } => {
                array!["recordWait", engine.as_ref(), expected.value(), h]
            }
            Self::Admit { engine, prior } => array!["admit", engine.as_ref(), prior.value(), h],
            Self::ResumeSlow { expected, resume } => {
                array!["resumeSlow", expected.value(), resume.value(), h]
            }
            Self::Observe => array!["observe", h],
            Self::Control { epoch } => array!["control", epoch, h],
            Self::PrivateVerdict => array!["privateVerdict", h],
        })
    }

    pub(in crate::socket) fn decode(value: &Value, private: bool) -> io::Result<(Self, Hook)> {
        let (payload, fields) = value
            .as_array()
            .and_then(|a| a.split_last())
            .ok_or_else(invalid)?;
        let op = match fields {
            [tag, target] if *tag == "preflight" => Self::preflight(engine_id(target, private)?),
            [tag, target, prior] if *tag == "leave" || *tag == "recordWait" => {
                let engine = engine_id(target, private)?;
                let expected = Stamp::read(prior).ok_or_else(invalid)?;
                if *tag == "leave" {
                    Self::Leave { engine, expected }
                } else {
                    Self::RecordWait { engine, expected }
                }
            }
            [tag, target, prior] if *tag == "admit" => Self::Admit {
                engine: engine_id(target, private)?,
                prior: Prior::read(prior).ok_or_else(invalid)?,
            },
            [tag, prior, data] if *tag == "resumeSlow" && !private => Self::ResumeSlow {
                expected: Stamp::read(prior).ok_or_else(invalid)?,
                resume: SlowResume::read(data)?,
            },
            [tag] if *tag == "observe" && !private => Self::Observe,
            [tag, epoch] if *tag == "control" && !private => Self::Control {
                epoch: epoch
                    .as_str()
                    .filter(|s| history(s))
                    .ok_or_else(invalid)?
                    .into(),
            },
            [tag] if *tag == "privateVerdict" && private => Self::PrivateVerdict,
            _ => return Err(invalid()),
        };
        let hook = Hook::decode(payload).map_err(|_| invalid())?;
        if !op.valid_for(&hook) {
            return Err(invalid());
        }
        Ok((op, hook))
    }

    fn valid_for(&self, hook: &Hook) -> bool {
        matches!(
            hook.harness,
            Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
        ) && (!matches!(self, Self::ResumeSlow { .. }) || hook.agent == "main")
            && self.accepts(&hook.action)
    }

    fn accepts(&self, action: &Action) -> bool {
        match self {
            Self::Admit { prior, .. } => prior.accepts(action),
            Self::Observe => matches!(action, Action::Poll(_) | Action::Cancel(_)),
            Self::Control { .. } => matches!(
                action,
                Action::Poll(_) | Action::Cancel(_) | Action::Verdict { .. }
            ),
            Self::PrivateVerdict => matches!(action, Action::Verdict { .. }),
            _ => {
                let Action::Prepare(p) = action else {
                    return false;
                };
                p.generation.is_none()
                    && match self {
                        Self::Leave { expected, .. } => {
                            expected.leave.is_none()
                                && matches!(p.event, Event::SubagentStop { fork: false, .. })
                        }
                        Self::RecordWait { expected, .. } | Self::ResumeSlow { expected, .. } => {
                            expected.leave.is_none()
                                && matches!(p.event, Event::StopSlow { guarded: false })
                        }
                        Self::Preflight | Self::EnginePreflight(_) => true,
                        _ => false,
                    }
            }
        }
    }
}
