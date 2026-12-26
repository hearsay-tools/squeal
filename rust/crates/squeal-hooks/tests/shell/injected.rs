use super::*;
use squeal_hooks::{Action, Answer, Hook, Process};

// Project the TS observations onto one normalized event per admitted entry.
// This is an assertion after run(), never an input to the scripted port.
fn expected_event(entry: &str, calls: &[Value]) -> Event {
    let op = &calls[0];
    let input = &op["input"];
    let child = input.get("agent_id").is_some();
    match op["op"].as_str().unwrap() {
        "startSession" => {
            let source = input["source"].as_js_str().cloned();
            if child {
                Event::SubagentStart { source }
            } else {
                Event::Start { source }
            }
        }
        "submitPrompt" if entry == "pre-invocation" => Event::PreInvocation {
            first: op["register"].as_bool().unwrap(),
        },
        "submitPrompt" => Event::Prompt {
            interactive: op["register"].as_bool().unwrap(),
        },
        "beforeTool" => Event::Before {
            tool: op["call"]["toolName"].as_js_str().unwrap().clone(),
            command: op["call"]["command"].as_js_str().cloned(),
            cwd: op["call"]["cwd"].as_js_str().unwrap().clone(),
            stays: false,
        },
        "open" => match (entry, calls[1]["op"].as_str().unwrap()) {
            ("post-tool-batch", "deliver") => Event::PostToolBatch {
                edited: calls[1]["edited"].as_bool().unwrap(),
            },
            ("post-tool-use", "deliver") => Event::PostToolUse,
            ("pre-invocation", "deliver") => Event::PreInvocation { first: false },
            ("interrupt", "endTurn") => Event::Interrupt,
            ("stop", "endTurn") => Event::Stop {
                active: false,
                guarded: true,
            },
            other => panic!("unexpected open: {other:?}"),
        },
        "stopFork" => Event::SubagentStop {
            active: input["stop_hook_active"].as_bool().unwrap_or(false),
            fork: true,
        },
        "stopTurn" => {
            let active = input["stopHookActive"].as_bool().unwrap();
            if child {
                Event::SubagentStop {
                    active,
                    fork: false,
                }
            } else {
                Event::Stop {
                    active,
                    guarded: false,
                }
            }
        }
        "stopSlow" => Event::StopSlow { guarded: false },
        "waitIdle" => Event::Wait {
            timeout_ms: op["timeoutMs"].as_i64().unwrap().try_into().unwrap(),
        },
        other => panic!("unexpected decision: {other}"),
    }
}

pub(super) fn assert_calls(row: &Value, f: &Fixture) {
    let name = row["name"].as_str().unwrap();
    let entry = row["entry"].as_str().unwrap();
    let calls = row["calls"].as_array().unwrap();
    let mut trace = Vec::new();
    let mut events = Vec::new();
    for (index, call) in calls.iter().enumerate() {
        let input = &call["input"];
        let session = input["session_id"].as_js_str();
        let agent = input["agent_id"].as_js_str();
        match call["op"].as_str().unwrap() {
            "locate" | "setRoot" | "forgetRoot" => trace.push(call.clone()),
            "endSession" => trace.push(object! {
                "op" => "endSession", "session" => session, "agent" => agent,
                "roots" => call["roots"].clone(),
            }),
            // These are owner-side operations inside one Before, delivery or end-turn.
            "testCommandOf"
            | "denyOnRegression"
            | "denyCurrentTestCommand"
            | "deliver"
            | "endTurn" => (),
            "open" if entry == "pre-tool-use" => (),
            _ => {
                events.push(expected_event(entry, &calls[index..]));
                trace.push(object! {
                    "op" => "prepare", "session" => session, "agent" => agent,
                    "root" => call["root"].clone(),
                });
            }
        }
    }
    assert_eq!(f.calls, trace, "{name} calls");
    assert!(f.events == events, "{name} normalized event");
}

// The oracle scripts shared decisions, not native Answer variants.
fn answer(event: &Event, harness: Harness, reply: Value) -> Result<Answer, Fault> {
    use Answer::*;
    if reply["fault"].as_bool() == Some(true) {
        return Err(Fault("Error: fixture fault"));
    }
    if reply.is_null() {
        return Ok(Silent);
    }
    let hold = if harness == Harness::Antigravity {
        Continue
    } else {
        Block
    };
    Ok(match event {
        Event::Stop { .. } | Event::SubagentStop { .. } => {
            if let Some(news) = reply["news"].as_js_str() {
                match (harness, event) {
                    (Harness::ClaudeCode, _) => Context(news.clone()),
                    (_, Event::SubagentStop { .. }) => Silent,
                    _ => hold(news.clone()),
                }
            } else {
                hold(reply["block"].as_js_str().unwrap().clone())
            }
        }
        _ => {
            let Value::String(text) = reply else {
                panic!("expected text")
            };
            match event {
                Event::Before { .. } => Deny(text),
                Event::Wait { .. } => Wake(text),
                Event::StopSlow { .. } => hold(text),
                _ => Context(text),
            }
        }
    })
}

impl Port for Fixture {
    type Report = ();
    fn end_session(&mut self, i: &Input, roots: &[Location]) -> Result<(), Fault> {
        self.calls.push(object! {
            "op" => "endSession", "session" => &i.session, "agent" => i.agent.as_ref(),
            "roots" => roots.iter().map(|r| &r.root).collect::<Vec<_>>(),
        });
        Ok(())
    }
    fn decide(&mut self, c: &Call) -> (Result<Answer, Fault>, Option<()>) {
        let hook = c.prepare(None, 123, Some(Process::Pid(42)));
        let decoded = Hook::decode(&hook.encode().unwrap()).unwrap();
        assert!(decoded == hook);
        let Action::Prepare(p) = decoded.action else {
            panic!("expected prepare")
        };
        assert_eq!(decoded.session, c.input.session);
        assert_eq!(
            decoded.agent,
            c.input.agent.clone().unwrap_or_else(|| "main".into())
        );
        assert_eq!(&p.command, c.command);
        assert_eq!(p.skill.as_ref(), c.skill);
        self.calls.push(object! {
            "op" => "prepare", "session" => decoded.session, "agent" => c.input.agent.as_ref(),
            "root" => &c.at.root,
        });
        self.events.push(p.event);
        // Only edits and recognized test commands consult the scripted denial.
        match c.event {
            Event::Before { tool, command, .. } => {
                let traits = c.harness.traits();
                let edit = traits.edit_tools.iter().any(|name| tool == *name);
                let test =
                    tool == traits.shell_tool && command.as_ref().is_some_and(|s| !s.is_empty());
                if !edit && !test {
                    return (Ok(Answer::Silent), None);
                }
            }
            Event::Interrupt
            | Event::Stop { guarded: true, .. }
            | Event::SubagentStop { fork: true, .. } => return (Ok(Answer::Silent), None),
            _ => (),
        }
        if self.held {
            self.receipt.push("prepare");
        }
        let answer = answer(c.event, c.harness, self.reply.take().unwrap());
        (answer, self.held.then_some(()))
    }
    fn elapsed_ms(&self) -> u64 {
        self.elapsed
    }
    fn write(&mut self, stream: Stream, bytes: &[u8], bound_ms: Option<u32>) -> bool {
        if self.held && self.write != "stall" {
            assert_eq!(bound_ms, Some(2000));
        }
        match stream {
            Stream::Out => {
                self.stdout.extend(bytes);
                self.receipt.push("stdout");
            }
            Stream::Err => {
                self.stderr.extend(bytes);
                self.receipt.push("stderr");
            }
        }
        match self.write.as_str() {
            "stall" => {
                assert_eq!(bound_ms, Some(1));
                false
            }
            "error" => {
                self.receipt.push("error");
                false
            }
            _ => {
                self.receipt.push("ok");
                true
            }
        }
    }
    fn verdict(&mut self, _: (), accepted: bool) {
        self.receipt
            .push(if accepted { "commit" } else { "abandon" });
    }
}
