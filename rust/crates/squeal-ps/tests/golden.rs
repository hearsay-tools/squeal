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
use common::{TempDir, golden, number, opt, remove_tree, write_entries};
use squeal_json::Value;
use squeal_ps::{LocalZone, ProcSource};

struct ProcWorld {
    root: PathBuf,
    ss: Rc<RefCell<Option<String>>>,
    own_uid: f64,
}

impl World for ProcWorld {
    fn change(&self, step: &Value) {
        match step["op"].as_str() {
            Some("set") => {
                assert_eq!(step["command"], "ss");
                *self.ss.borrow_mut() = step["output"].as_str().map(str::to_owned);
            }
            Some("remove") => remove_tree(&self.root.join(step["path"].as_str().unwrap())),
            Some("add") => write_entries(&self.root, &step["entries"]),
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
    write_entries(&root, &input["tree"]);
    let ss = Rc::new(RefCell::new(input["ss"].as_str().map(str::to_owned)));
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
