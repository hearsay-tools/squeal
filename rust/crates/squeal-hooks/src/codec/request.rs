use super::*;
use Harness::*;

fn id(v: &Value) -> Result<JsString> {
    let s = nonempty(v, 1024)?;
    // The existing consumer slot key uses a newline between session and agent.
    if s.units().any(|u| u == 10) {
        return Err(Invalid);
    }
    Ok(s)
}

fn process(v: &Value) -> Result<Process> {
    let pid = |v| bounded(v, i32::MAX as u32);
    match fields(v)? {
        [p] => Ok(Process::Pid(pid(p)?)),
        [p, start, ns] => Ok(Process::Identified {
            pid: pid(p)?,
            start_time: integer(start)?,
            pid_namespace: nonempty(ns, 128)?.as_str().ok_or(Invalid)?.into(),
        }),
        _ => Err(Invalid),
    }
}
fn process_value(p: &Process) -> Value {
    match p {
        Process::Pid(pid) => array![i64::from(*pid)],
        Process::Identified {
            pid,
            start_time,
            pid_namespace,
        } => array![i64::from(*pid), *start_time, pid_namespace],
    }
}

impl<A> Hook<A> {
    fn decode_with(
        v: &Value,
        read: impl FnOnce(Harness, bool, &Value) -> Result<A>,
    ) -> Result<Self> {
        let [Value::Int(VERSION), h, s, a, action] = fields(v)? else {
            return Err(Invalid);
        };
        let harness = [ClaudeCode, Codex, Antigravity, Pi, OpenCode]
            .into_iter()
            .find(|k| *h == k.name())
            .ok_or(Invalid)?;
        let session = id(s)?;
        let agent = id(a)?;
        let main = agent == "main";
        if !main && matches!(harness, Pi | Antigravity) {
            return Err(Invalid);
        }
        let action = read(harness, main, action)?;
        size(v, MAX_REQUEST_BYTES)?;
        Ok(Hook {
            harness,
            session,
            agent,
            action,
        })
    }
    fn payload(&self, action: Value) -> Value {
        array![
            VERSION,
            self.harness.name(),
            &self.session,
            &self.agent,
            action
        ]
    }
}

impl Hook {
    /// Only for the route with a mandatory engine registration pin.
    pub fn decode(v: &Value) -> Result<Self> {
        Self::decode_with(v, |h, main, a| {
            Ok(match tagged(a)? {
                ("prepare", [pin, start, p, command, skill, e, suffix @ ..]) => {
                    if !h.traits().skill && !skill.is_null() {
                        return Err(Invalid);
                    }
                    let prepare = Box::new(Prepare {
                        generation: optional(pin, generation)?,
                        started_ms: integer(start)?,
                        process: optional(p, process)?,
                        command: nonempty(command, 8192)?,
                        skill: optional(skill, |s| nonempty(s, 4096))?,
                        event: Event::read(h, main, e)?,
                    });
                    match suffix {
                        [] => Action::Prepare(prepare),
                        [tag]
                            if *tag == "kept"
                                && !pin.is_null()
                                && matches!(&prepare.event, Event::Start { source } if keep_source(h, source.as_ref())) =>
                        {
                            Action::PrepareKept(prepare)
                        }
                        [g] if h == Pi && !pin.is_null() && g == pin => {
                            Action::PrepareHanded(prepare)
                        }
                        _ => return Err(Invalid),
                    }
                }
                ("poll", [w]) => Action::Poll(wait(w)?),
                ("cancel", [w]) => Action::Cancel(wait(w)?),
                ("verdict", [r, accepted]) => Action::Verdict {
                    report: report(r)?,
                    accepted: flag(accepted)?,
                },
                _ => return Err(Invalid),
            })
        })
    }

    pub fn encode(&self) -> Result<Value> {
        let v = self.payload(match &self.action {
            Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p) => {
                let mut fields = vec![
                    "prepare".into(),
                    p.generation.as_ref().map(|g| &g.0).into(),
                    p.started_ms.into(),
                    p.process.as_ref().map(process_value).into(),
                    (&p.command).into(),
                    p.skill.as_ref().into(),
                    p.event.value(),
                ];
                if matches!(self.action, Action::PrepareHanded(_)) {
                    fields.push((&p.generation.as_ref().ok_or(Invalid)?.0).into());
                } else if matches!(self.action, Action::PrepareKept(_)) {
                    fields.push("kept".into());
                }
                Value::Array(fields)
            }
            Action::Poll(w) => array!["poll", &w.0],
            Action::Cancel(w) => array!["cancel", &w.0],
            Action::Verdict { report, accepted } => array!["verdict", &report.0, *accepted],
        });
        Self::decode(&v)?;
        Ok(v)
    }

    /// Separate daemon route. No missing-registration fallback in `decode`.
    pub fn decode_lifecycle(v: &Value) -> Result<Hook<Lifecycle>> {
        Hook::decode_with(v, |h, main, a| {
            Ok(match tagged(a)? {
                ("open", [p, origin]) => Lifecycle::Open {
                    process: optional(p, process)?,
                    origin: match tagged(origin)? {
                        ("start", [s]) => Origin::Start {
                            source: event::source(h, s)?,
                        },
                        ("register", []) if h == OpenCode => Origin::Register,
                        ("inTurn", [primed]) => Origin::InTurn {
                            primed: flag(primed)?,
                        },
                        _ => return Err(Invalid),
                    },
                },
                ("endSession", [pin]) if main && h != Antigravity => Lifecycle::EndSession {
                    generation: optional(pin, generation)?,
                },
                ("endConsumer", [pin]) if h == OpenCode => Lifecycle::EndConsumer {
                    generation: optional(pin, generation)?,
                },
                _ => return Err(Invalid),
            })
        })
    }
}

fn keep_source(harness: Harness, source: Option<&JsString>) -> bool {
    matches!(
        (harness, source.and_then(JsString::as_str)),
        (ClaudeCode | Codex, Some("compact" | "reload")) | (Pi, Some("reload"))
    )
}

impl Hook<Lifecycle> {
    /// Eligibility only. The lifecycle owner supplies the actual disposition.
    pub fn allows_kept(&self) -> bool {
        let Lifecycle::Open {
            origin: Origin::Start { source },
            ..
        } = &self.action
        else {
            return false;
        };
        self.agent == "main" && keep_source(self.harness, source.as_ref())
    }

    pub fn encode(&self) -> Result<Value> {
        let v = self.payload(match &self.action {
            Lifecycle::Open { process, origin } => array![
                "open",
                process.as_ref().map(process_value),
                match origin {
                    Origin::Start { source } => array!["start", source.as_ref()],
                    Origin::Register => array!["register"],
                    Origin::InTurn { primed } => array!["inTurn", *primed],
                }
            ],
            Lifecycle::EndSession { generation } => {
                array!["endSession", generation.as_ref().map(|g| &g.0)]
            }
            Lifecycle::EndConsumer { generation } => {
                array!["endConsumer", generation.as_ref().map(|g| &g.0)]
            }
        });
        Hook::decode_lifecycle(&v)?;
        Ok(v)
    }
}
