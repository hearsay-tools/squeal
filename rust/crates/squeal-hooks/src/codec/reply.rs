use super::*;
use squeal_json::object;

fn envelope(v: &Value) -> Result<(&str, &[Value])> {
    if v.as_object().is_none_or(|o| o.len() != 1) {
        return Err(Invalid);
    }
    let [Value::Int(VERSION), tag, rest @ ..] = fields(&v["hook"])? else {
        return Err(Invalid);
    };
    Ok((tag.as_str().ok_or(Invalid)?, rest))
}

impl LifecycleReply {
    pub fn decode(v: &Value) -> Result<Self> {
        Ok(match envelope(v)? {
            ("miss", []) => Self::Miss,
            ("opened", [pin]) => Self::Opened(generation(pin)?),
            ("kept", [pin]) => Self::Kept(generation(pin)?),
            ("ended", [Value::Int(n @ 0..=1)]) => Self::Ended(*n as u32),
            _ => return Err(Invalid),
        })
    }
    pub fn encode(&self) -> Result<Value> {
        let payload = match self {
            Self::Miss => array![VERSION, "miss"],
            Self::Opened(g) => array![VERSION, "opened", &g.0],
            Self::Kept(g) => array![VERSION, "kept", &g.0],
            Self::Ended(count) => array![VERSION, "ended", i64::from(*count)],
        };
        let v = object! {"hook" => payload};
        Self::decode(&v)?;
        Ok(v)
    }
}

impl Reply {
    pub fn decode(v: &Value) -> Result<Self> {
        let reply = match envelope(v)? {
            ("miss", []) => Self::Miss,
            ("pending", [w, ms]) => Self::Pending {
                wait: wait(w)?,
                retry_ms: bounded(ms, MAX_POLL_MS)?,
            },
            ("cancelled", [w]) => Self::Cancelled(wait(w)?),
            ("verdict", [r, accepted]) => Self::Verdict {
                report: report(r)?,
                accepted: flag(accepted)?,
            },
            ("renewed", [prior, pin, r, a]) => {
                let prior = generation(prior)?;
                let generation = generation(pin)?;
                let answer = Answer::read(a)?;
                let delta =
                    matches!(&answer, Answer::Delta { text: Some(news), .. } if !news.is_empty());
                if prior == generation || !(answer.pi_header() || delta) {
                    return Err(Invalid);
                }
                Self::Renewed {
                    prior,
                    generation,
                    report: report(r)?,
                    answer,
                }
            }
            ("answer", [pin, r, a, evidence]) => {
                let answer = Answer::read(a)?;
                let report = optional(r, report)?;
                let registration = match (evidence.as_str(), &answer) {
                    (Some("included"), a) if report.is_some() && a.pi_header() => {
                        PiRegistration::Included
                    }
                    (
                        Some("cleared"),
                        Answer::Text(_)
                        | Answer::Run { .. }
                        | Answer::Silent
                        | Answer::Reason(_)
                        | Answer::Report(_),
                    ) => PiRegistration::Cleared,
                    _ => return Err(Invalid),
                };
                Self::PiAnswer {
                    generation: generation(pin)?,
                    report,
                    answer,
                    registration,
                }
            }
            ("answer", [pin, r, a]) if !pin.is_null() || r.is_null() => Self::Answer {
                generation: optional(pin, generation)?,
                report: optional(r, report)?,
                answer: Answer::read(a)?,
            },
            _ => return Err(Invalid),
        };
        size(v, MAX_REPLY_BYTES)?;
        Ok(reply)
    }
    pub fn encode(&self) -> Result<Value> {
        let payload = match self {
            Self::Miss => array![VERSION, "miss"],
            Self::Pending { wait, retry_ms } => {
                array![VERSION, "pending", &wait.0, i64::from(*retry_ms)]
            }
            Self::Cancelled(w) => array![VERSION, "cancelled", &w.0],
            Self::Verdict { report, accepted } => array![VERSION, "verdict", &report.0, *accepted],
            Self::Renewed {
                prior,
                generation,
                report,
                answer,
            } => array![
                VERSION,
                "renewed",
                &prior.0,
                &generation.0,
                &report.0,
                answer.value()
            ],
            Self::PiAnswer {
                generation,
                report,
                answer,
                registration,
            } => array![
                VERSION,
                "answer",
                &generation.0,
                report.as_ref().map(|r| &r.0),
                answer.value(),
                match registration {
                    PiRegistration::Included => "included",
                    PiRegistration::Cleared => "cleared",
                }
            ],
            Self::Answer {
                generation,
                report,
                answer,
            } => array![
                VERSION,
                "answer",
                generation.as_ref().map(|g| &g.0),
                report.as_ref().map(|r| &r.0),
                answer.value()
            ],
        };
        let v = object! {"hook" => payload};
        Self::decode(&v)?;
        Ok(v)
    }
}

fn message(v: &Value) -> Result<JsString> {
    text(v, MAX_REPLY_BYTES)
}

// Policy permits fractional stop.waitMs. It is not a socket deadline or polling interval.
fn stop_wait(v: &Value) -> Result<f64> {
    match v {
        Value::Int(_) => Ok(integer(v)? as f64),
        Value::Real(ms) if ms.is_finite() && *ms >= 0.0 => Ok(*ms),
        _ => Err(Invalid),
    }
}

fn wait_value(ms: f64) -> Value {
    if (0.0..=MAX_SAFE_INTEGER as f64).contains(&ms) && ms.fract() == 0.0 {
        Value::Int(ms as i64)
    } else {
        Value::Real(ms)
    }
}

impl Answer {
    // The tag asserts inclusion. Only check for a field that could carry it.
    fn pi_header(&self) -> bool {
        match self {
            Self::Text(Some(news))
            | Self::Run {
                news: Some(news), ..
            } => !news.is_empty(),
            _ => false,
        }
    }

    fn read(v: &Value) -> Result<Self> {
        use Answer::*;
        Ok(match tagged(v)? {
            ("silent", []) => Silent,
            ("context", [s]) => Context(message(s)?),
            ("deny", [s]) => Deny(message(s)?),
            ("block", [s]) => Block(message(s)?),
            ("continue", [s]) => Continue(message(s)?),
            ("wake", [s]) => Wake(message(s)?),
            ("text", [s]) => Text(optional(s, message)?),
            ("reason", [s]) => Reason(optional(s, message)?),
            ("report", [s]) => Report(optional(s, message)?),
            ("run", [p, n]) => Run {
                primer: optional(p, message)?,
                news: optional(n, message)?,
            },
            ("register", [reg, header, p, ms]) => Register {
                registered: flag(reg)?,
                header: optional(header, message)?,
                primer: optional(p, message)?,
                stop_wait_ms: optional(ms, stop_wait)?,
            },
            ("delta", [s, ms, p @ ..]) if p.len() <= 1 => Delta {
                text: optional(s, message)?,
                stop_wait_ms: optional(ms, stop_wait)?,
                primer: p.first().map(|v| optional(v, message)).transpose()?,
            },
            ("endTurn", [ended]) => EndTurn {
                ended: flag(ended)?,
            },
            ("pong", []) => Pong,
            _ => return Err(Invalid),
        })
    }

    fn value(&self) -> Value {
        use Answer::*;
        match self {
            Silent => array!["silent"],
            Context(s) => array!["context", s],
            Deny(s) => array!["deny", s],
            Block(s) => array!["block", s],
            Continue(s) => array!["continue", s],
            Wake(s) => array!["wake", s],
            Text(s) => array!["text", s.as_ref()],
            Reason(s) => array!["reason", s.as_ref()],
            Report(s) => array!["report", s.as_ref()],
            Run { primer, news } => array!["run", primer.as_ref(), news.as_ref()],
            Register {
                registered,
                header,
                primer,
                stop_wait_ms,
            } => array![
                "register",
                *registered,
                header.as_ref(),
                primer.as_ref(),
                stop_wait_ms.map(wait_value)
            ],
            Delta {
                text,
                stop_wait_ms,
                primer,
            } => match primer {
                None => array!["delta", text.as_ref(), stop_wait_ms.map(wait_value)],
                Some(p) => array![
                    "delta",
                    text.as_ref(),
                    stop_wait_ms.map(wait_value),
                    p.as_ref()
                ],
            },
            EndTurn { ended } => array!["endTurn", *ended],
            Pong => array!["pong"],
        }
    }
}
