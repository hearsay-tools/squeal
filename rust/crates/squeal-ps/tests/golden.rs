//! Row 032-18: `test/contracts/ps-source/ps-source.jsonl`, generated from TypeScript's
//! `createProcSource` and `createDarwinSource`, reproduced line by line. Each `/proc` case's
//! tree is rebuilt from the golden's entries; each macOS case runs over its recorded outputs,
//! `node:os` values and time zone. Then every case runs again in a child process with `TZ` set
//! to its zone and the machine's [`LocalZone`], so the C library's zone agrees with Node's.

#![cfg(unix)]

mod common;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use common::darwin::{darwin_case, recorded_zone};
use common::steps::{World, joined, outcome, run_steps};
use common::{
    TempDir, golden, nullable_text, number, opt, output_text, remove_tree, write_entries,
};
use squeal_json::{Object, Value};
use squeal_ps::{LocalZone, ProcSource};

struct ProcWorld {
    root: PathBuf,
    ss: Rc<RefCell<Option<String>>>,
    own_uid: f64,
}

impl World for ProcWorld {
    fn change(&self, index: usize, step: &Value) {
        match step["op"].as_str() {
            Some("set") => {
                assert_eq!(step["command"], "ss");
                *self.ss.borrow_mut() =
                    output_text(step, "output", &format!("input.steps[{index}].output"));
            }
            Some("remove") => remove_tree(&self.root.join(step["path"].as_str().unwrap())),
            Some("add") => write_entries(&self.root, &step["entries"], "step.entries"),
            other => panic!("a /proc case has no {other:?} step"),
        }
    }

    fn file_key_path(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    fn uid(&self, uid: Option<f64>) -> Value {
        match uid {
            Some(u) if u == self.own_uid => Value::from("self"),
            other => opt(other),
        }
    }
}

fn proc_case(input: &Value) -> String {
    use std::os::unix::fs::MetadataExt;
    let dir = TempDir::new("proc");
    let root = dir.path().to_owned();
    write_entries(&root, &input["tree"], "input.tree");
    let ss = Rc::new(RefCell::new(output_text(input, "ss", "input.ss")));
    let commands = Rc::new(RefCell::new(Vec::new()));
    let cpus = number(&input["cpus"]);
    let (ss_run, log) = (Rc::clone(&ss), Rc::clone(&commands));
    let source =
        ProcSource::new(&root)
            .with_cpus(move || cpus)
            .with_runner(move |command, args| {
                log.borrow_mut().push(joined(command, args));
                if command == "ss" {
                    ss_run.borrow().clone()
                } else {
                    None
                }
            });
    let own_uid = f64::from(std::fs::metadata(&root).unwrap().uid());
    let world = ProcWorld { root, ss, own_uid };
    outcome(run_steps(&source, &input["steps"], &world), &commands)
}

#[test]
fn every_golden_line_is_reproduced() {
    let (header, cases) = golden();
    let mut failures = Vec::new();
    for case in &cases {
        let name = case["name"].as_str().expect("name");
        let got = match case["kind"].as_str() {
            Some("proc") => proc_case(&case["input"]),
            Some("darwin") => darwin_case(
                &header,
                &case["input"],
                recorded_zone(&case["input"]["zone"]),
            ),
            other => panic!("unknown kind {other:?}"),
        };
        if got != squeal_json::to_string(&case["output"]) {
            failures.push(format!(
                "{name}:\n  want {}\n  got  {got}",
                squeal_json::to_string(&case["output"])
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
    assert!(cases.len() >= 27, "{} cases", cases.len());
}

/// Each macOS case again in a child process with `TZ` set to its zone, through `localtime_r`.
#[test]
fn the_local_zone_agrees_with_node() {
    let (_, cases) = golden();
    let exe = std::env::current_exe().unwrap();
    for case in cases.iter().filter(|c| c["kind"] == "darwin") {
        let name = case["name"].as_str().unwrap();
        let zone = case["input"]["zone"]["name"].as_str().unwrap();
        let out = std::process::Command::new(&exe)
            .args([
                "--exact",
                "local_zone_child",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("SQUEAL_PS_LOCAL_CASE", name)
            .env("TZ", zone)
            .output()
            .unwrap();
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"),
            "{name} in TZ={zone}:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// The child of [`the_local_zone_agrees_with_node`]; does nothing on its own.
#[test]
fn local_zone_child() {
    let Ok(name) = std::env::var("SQUEAL_PS_LOCAL_CASE") else {
        return;
    };
    let (header, cases) = golden();
    let case = cases
        .iter()
        .find(|c| c["name"] == name.as_str())
        .expect("the case");
    let got = darwin_case(&header, &case["input"], Box::new(LocalZone));
    assert_eq!(
        got,
        squeal_json::to_string(&case["output"]),
        "{name} with the local zone"
    );
}

/// The wrong JSON types a recorded command output may not have, and `None` for missing.
fn wrong_outputs() -> Vec<(&'static str, Option<Value>)> {
    vec![
        ("true", Some(Value::Bool(true))),
        ("42", Some(Value::Int(42))),
        ("[]", Some(Value::Array(Vec::new()))),
        ("{}", Some(Value::Object(Object::new()))),
        ("missing", None),
    ]
}

/// `object` with `key` set to `value`, or left out for `None`.
fn with_field(object: &Value, key: &str, value: Option<Value>) -> Value {
    let mut out = Object::new();
    for (k, v) in object.as_object().expect("an object").iter() {
        if *k != key {
            out.insert(k, v.clone());
        }
    }
    if let Some(value) = value {
        out.insert(key, value);
    }
    Value::Object(out)
}

/// `input` with `steps[index]` replaced by `step`.
fn with_step(input: &Value, index: usize, step: Value) -> Value {
    let mut steps = input["steps"].as_array().expect("steps").clone();
    steps[index] = step;
    with_field(input, "steps", Some(Value::Array(steps)))
}

/// The panic message of `run`, which must fail.
fn failure(run: impl FnOnce() -> String) -> String {
    let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .expect_err("a wrong recorded output must fail the replay");
    match (error.downcast_ref::<String>(), error.downcast_ref::<&str>()) {
        (Some(text), _) => text.clone(),
        (None, Some(text)) => (*text).to_owned(),
        _ => String::new(),
    }
}

fn case<'c>(cases: &'c [Value], name: &str) -> &'c Value {
    cases.iter().find(|c| c["name"] == name).expect(name)
}

/// The index of the first step setting `command`'s output.
fn set_step(input: &Value, command: &str) -> usize {
    let steps = input["steps"].as_array().expect("steps");
    steps
        .iter()
        .position(|s| s["op"] == "set" && s["command"] == command)
        .expect("a set step")
}

#[test]
fn a_command_output_is_null_or_text_and_nothing_else() {
    let parent = |v: Option<Value>| with_field(&Value::Object(Object::new()), "out", v);
    assert_eq!(
        nullable_text(&parent(Some(Value::Null)), "out", "p"),
        Ok(None)
    );
    assert_eq!(
        nullable_text(&parent(Some(Value::from("x\n"))), "out", "p"),
        Ok(Some("x\n".to_owned()))
    );
    for (label, value) in wrong_outputs() {
        let error = nullable_text(&parent(value), "out", "input.outputs.ps").unwrap_err();
        assert!(error.starts_with("input.outputs.ps: "), "{label}: {error}");
    }
    assert!(nullable_text(&Value::Null, "out", "p").is_err());
}

#[test]
fn a_wrong_recorded_output_fails_every_replay() {
    let (header, cases) = golden();
    let darwin = case(&cases, "ps-fails-and-empty");
    let host = case(&cases, "host-outputs");
    let ss = case(&cases, "ss-outputs");
    for (label, value) in wrong_outputs() {
        // The initial macOS outputs (the review's probe), then a changed one.
        for key in ["ps", "vm_stat", "sysctl"] {
            let outputs = with_field(&darwin["input"]["outputs"], key, value.clone());
            let input = with_field(&darwin["input"], "outputs", Some(outputs));
            let zone = || recorded_zone(&darwin["input"]["zone"]);
            let message = failure(|| darwin_case(&header, &input, zone()));
            assert!(
                message.contains(&format!("input.outputs.{key}: ")),
                "{label}: {message}"
            );
        }
        let at = set_step(&host["input"], "sysctl");
        let step = with_field(&host["input"]["steps"][at], "output", value.clone());
        let input = with_step(&host["input"], at, step);
        let message = failure(|| darwin_case(&header, &input, recorded_zone(&input["zone"])));
        assert!(
            message.contains(&format!("input.steps[{at}].output: ")),
            "{label}: {message}"
        );

        // The initial `ss` output, then a changed one.
        let input = with_field(&ss["input"], "ss", value.clone());
        let message = failure(|| proc_case(&input));
        assert!(message.contains("input.ss: "), "{label}: {message}");
        let at = set_step(&ss["input"], "ss");
        let step = with_field(&ss["input"]["steps"][at], "output", value.clone());
        let input = with_step(&ss["input"], at, step);
        let message = failure(|| proc_case(&input));
        assert!(
            message.contains(&format!("input.steps[{at}].output: ")),
            "{label}: {message}"
        );
    }
}
