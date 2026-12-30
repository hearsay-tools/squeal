//! The envelopes of protocol.ts. Like HostRequest.a and HostReply.r, arguments and
//! successes are method-specific data. Keep their entire ordered JSON, including null.
use squeal_json::{JsString, Object, Value, array, object};

use crate::{HostStart, HostValues, Method, WireError, WireError::Invalid, integer, record, text};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Request {
        id: i64,
        method: Method,
        args: Vec<Value>,
    },
    Notice(Notice),
    Reply {
        id: i64,
        result: Result<Value, HostError>,
    },
    Event(Event),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Policy(Value),
    Forced(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostError {
    pub message: JsString,
    pub ends: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Note {
        text: JsString,
        topic: Option<JsString>,
    },
    Optimizer(Vec<JsString>),
    Values(HostValues),
    FileEnded {
        run: i64,
        test_file: Value,
    },
    BeforeForce {
        run: i64,
        env: Value,
    },
    Coverage(Value),
    Alive(i64),
}

impl Message {
    pub(crate) fn decode_owned(v: Value) -> Result<Self, WireError> {
        // Only a valid, unambiguous success may bypass the borrowed decoder.
        // Keep its arbitrary ordered payload, but transfer the allocation that
        // the frame parser already owns instead of recursively copying it.
        if let (None, None, Some(_), None) = (v.get("m"), v.get("ev"), v.get("r"), v.get("e")) {
            let id = integer(&v["id"], "id")?;
            let Value::Object(object) = v else {
                unreachable!("a success property belongs to an object")
            };
            return Ok(Self::Reply {
                id,
                result: Ok(object.into_value("r").expect("present success property")),
            });
        }
        Self::decode(&v)
    }

    pub(crate) fn decode(v: &Value) -> Result<Self, WireError> {
        // A missing success is not a null success. Reject ambiguous envelopes
        // rather than, for example, resolving a pending call with an event.
        match (v.get("m"), v.get("ev"), v.get("r"), v.get("e")) {
            (Some(m), None, None, None) => {
                let m = m.as_str().ok_or(Invalid("m"))?;
                let args = v["a"].as_array().ok_or(Invalid("a"))?;
                if let Some(id) = v.get("id") {
                    let method = Method::try_from(m)?;
                    if method == Method::Start {
                        let [start] = args.as_slice() else {
                            return Err(Invalid("start arguments"));
                        };
                        HostStart::try_from(start)?;
                    }
                    Ok(Self::Request {
                        id: integer(id, "id")?,
                        method,
                        args: args.clone(),
                    })
                } else {
                    match (m, args.as_slice()) {
                        ("policy", [policy]) => {
                            Ok(Self::Notice(Notice::Policy(record(policy, "policy")?)))
                        }
                        ("forced", [run]) => {
                            Ok(Self::Notice(Notice::Forced(integer(run, "forced.run")?)))
                        }
                        _ => Err(Invalid("notice")),
                    }
                }
            }
            (None, Some(ev), None, None) if v.get("id").is_none() => {
                Ok(Self::Event(Event::decode(ev, v)?))
            }
            (None, None, Some(r), None) => Ok(Self::Reply {
                id: integer(&v["id"], "id")?,
                result: Ok(r.clone()),
            }),
            (None, None, None, Some(e)) => Ok(Self::Reply {
                id: integer(&v["id"], "id")?,
                result: Err(HostError {
                    message: text(&e["message"], "e.message")?,
                    ends: match e.get("ends") {
                        None => false,
                        Some(Value::Bool(true)) => true,
                        _ => return Err(Invalid("e.ends")),
                    },
                }),
            }),
            _ => Err(Invalid("message envelope")),
        }
    }

    pub(crate) fn into_json(self) -> Value {
        match self {
            Self::Request { id, method, args } => {
                object! {"id" => id, "m" => method.as_str(), "a" => args}
            }
            Self::Notice(Notice::Policy(policy)) => {
                object! {"m" => "policy", "a" => array![policy]}
            }
            Self::Notice(Notice::Forced(run)) => object! {"m" => "forced", "a" => array![run]},
            Self::Reply { id, result: Ok(r) } => object! {"id" => id, "r" => r},
            Self::Reply { id, result: Err(e) } => {
                let mut error = Object::new();
                error.insert("message", e.message);
                if e.ends {
                    error.insert("ends", true);
                }
                object! {"id" => id, "e" => error}
            }
            Self::Event(event) => event.into_json(),
        }
    }
}

impl Event {
    fn decode(tag: &Value, v: &Value) -> Result<Self, WireError> {
        let run = || integer(&v["run"], "event.run");
        match tag.as_str() {
            Some("note") => Ok(Self::Note {
                text: text(&v["text"], "note.text")?,
                topic: v.get("topic").map(|t| text(t, "note.topic")).transpose()?,
            }),
            Some("optimizer") => Ok(Self::Optimizer(
                v["projects"]
                    .as_array()
                    .ok_or(Invalid("optimizer.projects"))?
                    .iter()
                    .map(|p| text(p, "optimizer.project"))
                    .collect::<Result<_, _>>()?,
            )),
            Some("values") => Ok(Self::Values(HostValues::try_from(&v["values"])?)),
            Some("fileEnded") => Ok(Self::FileEnded {
                run: run()?,
                test_file: record(&v["testFile"], "fileEnded.testFile")?,
            }),
            Some("beforeForce") => Ok(Self::BeforeForce {
                run: run()?,
                env: record(&v["env"], "beforeForce.env")?,
            }),
            Some("coverage") => Ok(Self::Coverage(record(&v["run"], "coverage.run")?)),
            Some("alive") => Ok(Self::Alive(run()?)),
            _ => Err(Invalid("ev")),
        }
    }

    fn into_json(self) -> Value {
        match self {
            Self::Note { text, topic } => {
                let mut note = Object::new();
                note.insert("ev", "note");
                note.insert("text", text);
                if let Some(topic) = topic {
                    note.insert("topic", topic);
                }
                note.into()
            }
            Self::Optimizer(projects) => object! {"ev" => "optimizer", "projects" => projects},
            Self::Values(values) => object! {"ev" => "values", "values" => values},
            Self::FileEnded { run, test_file } => {
                object! {"ev" => "fileEnded", "run" => run, "testFile" => test_file}
            }
            Self::BeforeForce { run, env } => {
                object! {"ev" => "beforeForce", "run" => run, "env" => env}
            }
            Self::Coverage(run) => object! {"ev" => "coverage", "run" => run},
            Self::Alive(run) => object! {"ev" => "alive", "run" => run},
        }
    }
}
