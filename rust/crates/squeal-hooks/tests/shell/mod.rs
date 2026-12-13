use super::*;
use squeal_hooks::{Action, Answer, Event, Hook, Process};
use squeal_json::{Object, array};

fn field(o: &mut Object, key: &str, value: Option<impl Into<Value>>) {
    if let Some(value) = value {
        o.insert(key, value);
    }
}

fn input(i: &Input) -> Object {
    let mut o = Object::new();
    o.insert("session_id", &i.session);
    field(&mut o, "cwd", i.cwd.as_ref());
    field(&mut o, "hook_event_name", i.event_name.as_ref());
    field(&mut o, "agent_id", i.agent.as_ref());
    field(&mut o, "agent_type", i.agent_type.as_ref());
    field(&mut o, "turn_id", i.turn.as_ref());
    field(&mut o, "tool_name", i.tool.as_ref());
    field(&mut o, "command", i.command.as_ref());
    field(&mut o, "tool_names", i.tools.as_ref());
    field(&mut o, "stop_hook_active", i.active);
    field(&mut o, "source", i.source.as_ref());
    // Preserve the Codex schema key in the shell oracle projection.
    field(&mut o, stringify!(transcript_path), i.transcript.as_ref());
    o
}

fn operation(op: &str, c: &Call) -> Object {
    let mut o = Object::new();
    o.insert("op", op);
    o.insert("input", input(c.input));
    o.insert("root", &c.at.root);
    o
}

fn tool(t: Tool) -> Object {
    let mut o = Object::new();
    o.insert("toolName", t.name);
    o.insert("cwd", t.cwd);
    field(&mut o, "command", t.command);
    o
}

impl Fixture {
    fn answer(&mut self) -> Result<Value, Fault> {
        if self.held {
            self.receipt.push("prepare");
        }
        let reply = self.reply.take().unwrap();
        if reply["fault"].as_bool() == Some(true) {
            Err(Fault("Error: fixture fault"))
        } else {
            Ok(reply)
        }
    }
    fn text(&mut self) -> Text {
        match self.answer()? {
            Value::Null => Ok(None),
            Value::String(s) => Ok(Some(s)),
            _ => panic!("expected text"),
        }
    }
}

impl Decisions for Fixture {
    type Consumer = Value;
    type Command = Value;
    fn start_session(&mut self, c: &Call) -> Text {
        self.calls.push(operation("startSession", c).into());
        self.text()
    }
    fn submit_prompt(&mut self, c: &Call, register: bool) -> Text {
        let mut op = operation("submitPrompt", c);
        op.insert("register", register);
        self.calls.push(op.into());
        self.text()
    }
    fn stop_turn(
        &mut self,
        c: &Call,
        active: bool,
        quiet: bool,
        traits: WaitingStop,
    ) -> Result<Stop, Fault> {
        let mut i = input(c.input);
        i.insert("stopHookActive", active);
        if quiet {
            i.insert("quiet", true);
        }
        self.calls.push(object! {"op"=>"stopTurn", "input"=>i, "root"=>&c.at.root, "waitingStop"=>waiting(traits)});
        let v = self.answer()?;
        Ok(if v.is_null() {
            Stop::Silent
        } else if let Some(t) = v["news"].as_js_str() {
            Stop::News(t.clone())
        } else {
            Stop::Block(v["block"].as_js_str().unwrap().clone())
        })
    }
    fn stop_slow(&mut self, c: &Call, traits: WaitingStop) -> Text {
        let mut op = operation("stopSlow", c);
        op.insert("waitingStop", waiting(traits));
        self.calls.push(op.into());
        self.text()
    }
    fn stop_fork(&mut self, c: &Call) -> Result<(), Fault> {
        self.calls.push(operation("stopFork", c).into());
        Ok(())
    }
    fn wait_idle(&mut self, c: &Call, ms: u32) -> Text {
        let mut op = operation("waitIdle", c);
        op.insert("timeoutMs", i64::from(ms));
        self.calls.push(op.into());
        self.text()
    }
    fn open(&mut self, c: &Call) -> Result<Option<Value>, Fault> {
        self.calls.push(operation("open", c).into());
        Ok(Some(
            object! {"worktreeId"=>squeal_keys::files::worktree_id(&c.at.root), "sessionId"=>&c.input.session, "agentId"=>c.input.agent.clone().unwrap_or_else(|| "main".into())},
        ))
    }
    fn deliver(&mut self, consumer: Value, edited: bool) -> Text {
        self.calls
            .push(object! {"op"=>"deliver", "consumer"=>consumer, "edited"=>edited});
        self.text()
    }
    fn end_turn(&mut self, consumer: Value) -> Result<(), Fault> {
        self.calls
            .push(object! {"op"=>"endTurn", "consumer"=>consumer});
        Ok(())
    }
    fn before_tool(&mut self, c: &Call, call: Tool) -> Result<(), Fault> {
        let mut op = operation("beforeTool", c);
        op.insert("call", tool(call));
        self.calls.push(op.into());
        Ok(())
    }
    fn test_command_of(&mut self, at: &Location, call: Tool) -> Result<Option<Value>, Fault> {
        self.calls
            .push(object! {"op"=>"testCommandOf", "root"=>&at.root, "call"=>tool(call)});
        Ok(call
            .command
            .filter(|s| !s.is_empty())
            .map(|_| object! {"runner"=>"vitest", "filters"=>array![]}))
    }
    fn deny_on_regression(
        &mut self,
        consumer: &Value,
        edit: bool,
        name: &JsString,
        command: &JsString,
    ) -> Text {
        self.calls.push(object! {"op"=>"denyOnRegression", "consumer"=>consumer.clone(), "call"=>object! {"edit"=>edit, "toolName"=>name, "command"=>command}});
        if edit { self.text() } else { Ok(None) }
    }
    fn now_ms(&self) -> i64 {
        123
    }
    fn deny_current_test_command(&mut self, consumer: Value, command: Value, now: i64) -> Text {
        self.calls.push(object! {"op"=>"denyCurrentTestCommand", "consumer"=>consumer, "command"=>command, "now"=>now});
        self.text()
    }
}

impl Port for Fixture {
    type Report = ();
    fn end_session(&mut self, i: &Input, roots: &[Location]) -> Result<(), Fault> {
        self.calls.push(object! {"op"=>"endSession", "input"=>input(i), "roots"=>roots.iter().map(|r| &r.root).collect::<Vec<_>>()});
        Ok(())
    }
    fn decide(&mut self, c: &Call) -> (Result<Answer, Fault>, Option<()>) {
        // Every admitted fixture event must cross the actual hook exchange unchanged.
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
        if let Event::Start { source } | Event::SubagentStart { source } = &p.event {
            assert_eq!(source, &c.input.source);
        }
        let answer = Call {
            event: &p.event,
            ..*c
        }
        .dispatch(self);
        (answer, self.receipt.contains(&"prepare").then_some(()))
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
    fn close(&mut self) {
        self.receipt.push("close");
    }
    fn sent(&mut self) {
        self.receipt.push("sent");
    }
}
