use squeal_hooks::{Event, Harness, WaitingStop, shell::*};
use squeal_json::{JsString, Value, object, parse};
use std::collections::BTreeMap;

mod injected;

const CASES: &str = include_str!("../../../../../test/contracts/hooks-shell/cases.jsonl");
const SHELLS: [Harness; 3] = [Harness::ClaudeCode, Harness::Codex, Harness::Antigravity];

fn waiting(w: WaitingStop) -> Value {
    object! {"recorded" => w.recorded, "recordKey" => w.record_key}
}

#[test]
fn traits() {
    let header = parse(CASES.lines().next().unwrap()).unwrap();
    let table = SHELLS.map(|h| {
        let t = h.traits();
        (h.name(), object! {
            "waitingStop" => waiting(t.waiting_stop.unwrap()),
            "registrationPrimer" => t.registration_primer, "skill" => t.skill,
            "editTools" => t.edit_tools, "readOnlyTools" => t.read_only_tools,
            "shellTool" => t.shell_tool,
            "beforeTool" => if t.before_every_call {"every-call"} else {"edits-and-test-commands"},
        })
    });
    assert_eq!(
        header,
        object! {"contract" => "hooks-shell", "version" => 1_i64,
        "runtime" => "0.1.811", "traits" => Value::Object(table.into_iter().collect())}
    );
}

#[derive(Default)]
struct Fixture {
    roots: BTreeMap<JsString, Location>,
    reply: Option<Value>,
    held: bool,
    elapsed: u64,
    write: String,
    calls: Vec<Value>,
    events: Vec<Event>,
    receipt: Vec<&'static str>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn location(root: &str) -> Location {
    Location {
        root: root.into(),
        common_dir: format!("{root}/.git"),
    }
}

impl Roots for Fixture {
    fn locate(&mut self, cwd: &JsString) -> Option<Location> {
        self.calls.push(object! {"op" => "locate", "cwd" => cwd});
        cwd.as_str()
            .filter(|s| matches!(*s, "/repo" | "/other"))
            .map(location)
    }
    fn get(&mut self, key: &JsString) -> Option<Location> {
        self.roots.get(key).cloned()
    }
    fn set(&mut self, key: &JsString, at: &Location) {
        self.calls
            .push(object! {"op" => "setRoot", "key" => key, "root" => &at.root});
        self.roots.insert(key.clone(), at.clone());
    }
    fn forget(&mut self, key: &JsString) {
        self.calls
            .push(object! {"op" => "forgetRoot", "key" => key});
        self.roots.remove(key);
    }
}

#[test]
fn replay() {
    let mut entries = std::collections::BTreeSet::new();
    let cases = CASES.lines().skip(1);
    assert_eq!(cases.clone().count(), 114);
    for line in cases {
        let row = parse(line).unwrap();
        let name = row["name"].as_str().unwrap();
        let harness = SHELLS
            .into_iter()
            .find(|h| row["harness"] == h.name())
            .unwrap();
        let entry = row["entry"].as_str().unwrap();
        entries.insert((harness.name(), entry.to_owned()));
        let mut f = Fixture {
            reply: Some(row["reply"].clone()),
            held: row["held"].as_bool().unwrap_or(false),
            write: row["write"].as_str().unwrap_or_default().into(),
            ..Fixture::default()
        };
        if let Some(roots) = row["roots"].as_object() {
            for (key, root) in roots.iter() {
                f.roots
                    .insert(key.clone(), location(root.as_str().unwrap()));
            }
        }
        let mut options = Options::new(
            harness,
            row["command"].as_js_str().unwrap().clone(),
            |key| row["env"][key].as_str(),
        );
        options.skill = row["skill"].as_js_str().cloned();
        if let Some(ms) = row["waiterTimeoutMs"].as_i64() {
            options.waiter_ms = ms.try_into().unwrap();
        }
        if f.write == "stall" {
            options.write_ms = 1;
        }
        let exit = run(entry, row["stdin"].as_str().unwrap(), &options, &mut f);
        injected::assert_calls(&row, &f);
        assert_eq!(
            f.stdout,
            row["stdout"].as_str().unwrap().as_bytes(),
            "{name} stdout"
        );
        assert_eq!(
            f.stderr,
            row["stderr"].as_str().unwrap().as_bytes(),
            "{name} stderr"
        );
        assert_eq!(row["exit"], i64::from(exit), "{name} exit");
        // The TS context's close and flush callbacks have no native counterpart.
        let receipt: Vec<_> = row["receipt"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| step.as_str().unwrap())
            .filter(|step| !matches!(*step, "close" | "sent"))
            .collect();
        assert_eq!(f.receipt, receipt, "{name} receipt");
    }
    assert_eq!(entries.len(), 23);
}

mod controls;

mod budget;

fn stop_bytes(harness: Harness, active: bool, text: &JsString) -> Vec<u8> {
    let input = squeal_json::to_string(&object! {
        "cwd" => "/repo",
        "session_id" => "s",
        "conversationId" => "s",
        "hook_event_name" => "Stop",
        "hookEventName" => "Stop",
        "stop_hook_active" => active,
        "continuationActive" => active,
    });
    let options = Options::new(harness, "squeal".into(), |_| None);
    let mut f = Fixture {
        reply: Some(object! {"block"=>text}),
        held: true,
        ..Fixture::default()
    };
    assert_eq!(run("stop", &input, &options, &mut f), 0);
    assert_eq!(f.receipt, ["prepare", "stdout", "ok", "commit"]);
    f.stdout
}

// 0.1.812 captures in wave-10b-host-evidence.md. The Antigravity cut
// bisects the lamp's surrogate pair, so the final unit is a JSON escape.
#[test]
fn stop_host_cut_matches_before_and_after_wire_projection() {
    use squeal_hooks::{Answer, Error, Generation, MAX_REPLY_BYTES, Reply, ReportId};
    use squeal_json::to_string;
    for harness in SHELLS {
        let anti = harness == Harness::Antigravity;
        let decision = if anti {
            Answer::Continue
        } else {
            Answer::Block
        };
        let reply = |answer| Reply::Answer {
            generation: Some(Generation(format!("g{}", "1".repeat(32)))),
            report: Some(ReportId(format!("r{}", "2".repeat(32)))),
            answer,
        };
        let overhead = if anti { 109 } else { 106 };
        for (unit, bytes, units) in [("\"", 2, 1), ("💡", 4, 2)] {
            for size in [
                8000,
                8001,
                9550,
                9551,
                10000,
                10001,
                MAX_REPLY_BYTES,
                MAX_REPLY_BYTES + 1,
            ] {
                let (room, cost) = if size >= MAX_REPLY_BYTES {
                    (size - overhead, bytes)
                } else {
                    (size, units)
                };
                let text: JsString = (unit.repeat(room / cost) + &"x".repeat(room % cost)).into();
                let raw = decision(text.clone());
                let encoded = room / cost * bytes + room % cost;
                let wire = reply(raw.clone()).encode();
                if size > MAX_REPLY_BYTES {
                    assert!(matches!(wire, Err(Error::TooLarge)));
                } else {
                    assert_eq!(to_string(&wire.unwrap()).len(), overhead + encoded);
                }
                let projected = reply(stop_for_wire(harness, &"squeal".into(), raw));
                if harness == Harness::ClaudeCode && size > MAX_REPLY_BYTES {
                    assert!(matches!(projected.encode(), Err(Error::TooLarge)));
                    continue;
                }
                let Reply::Answer {
                    answer: Answer::Block(s) | Answer::Continue(s),
                    ..
                } = Reply::decode(&projected.encode().unwrap()).unwrap()
                else {
                    panic!()
                };
                let expected = match harness {
                    Harness::Codex if size > 8000 => 15970,
                    Harness::Antigravity if size > 10000 => {
                        if units == 2 {
                            19970
                        } else {
                            19966
                        }
                    }
                    _ => encoded + if anti { 35 } else { 32 },
                };
                for active in [false, true] {
                    let stdout = stop_bytes(harness, active, &s);
                    assert_eq!(stdout.len(), expected);
                    assert!(stdout == stop_bytes(harness, active, &text));
                }
            }
        }
    }
}

#[test]
fn a_negative_slice_must_still_run_only_once() {
    use squeal_hooks::Answer;
    let raw = Answer::Block(format!("{}\n{}", "p".repeat(100), "x".repeat(200_000)).into());
    let command = "x".repeat(8001).into();
    // JS counts negative room from the end. Cutting the cut would change it again.
    assert!(stop_for_wire(Harness::Codex, &command, raw.clone()) == raw);
}

#[test]
fn a_command_in_the_background_is_named() {
    for (background, stays) in [
        (Value::Null, false),
        (false.into(), false),
        (true.into(), true),
    ] {
        let input = squeal_json::to_string(&object! {
            "cwd" => "/repo",
            "session_id" => "s", "hook_event_name" => "PreToolUse", "tool_name" => "Bash",
            "tool_input" => object! {"command"=>"sleep 9", "run_in_background"=>background},
        });
        let options = Options::new(Harness::ClaudeCode, "squeal".into(), |_| None);
        let mut f = Fixture {
            reply: Some(Value::Null),
            ..Fixture::default()
        };
        assert_eq!(run("pre-tool-use", &input, &options, &mut f), 0);
        let named = |e: &Event| matches!(e, Event::Before { stays: s, .. } if *s == stays);
        assert!(f.events.len() == 1 && named(&f.events[0]));
    }
}
