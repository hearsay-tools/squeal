use squeal_hooks::{Event, Harness, WaitingStop, shell::*};
use squeal_json::{JsString, Value, object, parse};
use std::collections::BTreeMap;

#[path = "shell/mod.rs"]
mod injected;

const CASES: &str = include_str!("../../../../test/contracts/hooks-shell/cases.jsonl");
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

#[path = "shell/controls.rs"]
mod controls;

#[path = "shell/budget.rs"]
mod budget;
