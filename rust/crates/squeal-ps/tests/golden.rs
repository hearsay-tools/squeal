//! Row 032-18: `test/contracts/ps-source/ps-source.jsonl`, generated from TypeScript's
//! `createProcSource` and `createDarwinSource`, reproduced line by line. Each `/proc` case's
//! tree is rebuilt from the golden's entries; each macOS case runs over its recorded outputs,
//! `node:os` values and time zone. Then every case runs again in a child process with `TZ` set
//! to its zone and the machine's [`LocalZone`], so the C library's zone agrees with Node's.

#![cfg(unix)]

mod common;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use common::{
    TempDir, golden, host, lock, num, number, obj, opt, remove_tree, row, strings, write_entries,
};
use squeal_json::Value;
use squeal_ps::{
    CpuMs, DarwinOs, DarwinSource, LocalZone, ProcSource, ProcessTable, PsSource, Zone,
};

/// The steps' changes to what a source reads next.
trait World {
    fn change(&self, step: &Value);
    fn file_key_path(&self, path: &str) -> PathBuf;
    fn uid(&self, uid: Option<f64>) -> Value;
}

/// Runs a case's steps: each call's result as the golden writes it.
fn run_steps(source: &dyn PsSource, steps: &Value, world: &dyn World) -> Vec<Value> {
    let mut tables: Vec<Option<ProcessTable>> = Vec::new();
    let mut results = Vec::new();
    for step in steps.as_array().expect("steps") {
        if step["op"] != "call" {
            world.change(step);
            continue;
        }
        let pid = || number(&step["pid"]);
        let mut table = None;
        let result = match step["method"].as_str().expect("method") {
            "properties" => obj([
                ("platform", Value::from(source.platform().as_str())),
                ("memoryKind", Value::from(source.memory_kind().as_str())),
                ("readsMarks", Value::Bool(source.reads_marks())),
            ]),
            "clockTicks" => num(source.clock_ticks()),
            "bootTime" => opt(source.boot_time()),
            "processTable" => {
                let pids: Option<Vec<f64>> = step
                    .get("pids")
                    .map(|p| p.as_array().expect("pids").iter().map(number).collect());
                let since = step.get("since").map(|i| {
                    let i = number(i) as usize;
                    tables[i].as_ref().expect("since names a table")
                });
                match source.process_table(pids.as_deref(), since) {
                    Ok(t) => {
                        let rows = t.iter().map(|r| row(r, |uid| world.uid(uid))).collect();
                        table = Some(t);
                        Value::Array(rows)
                    }
                    Err(e) => obj([("error", Value::from(e.to_string()))]),
                }
            }
            "cmdline" => strings(source.cmdline(pid())),
            "markOf" => source.mark_of(pid()).map_or(Value::Null, Value::from),
            "memory" => source.memory(pid()).map_or(Value::Null, |m| {
                obj([("bytes", num(m.bytes)), ("swapBytes", opt(m.swap_bytes))])
            }),
            "fds" => strings(source.fds(pid())),
            "locks" => source
                .locks()
                .map_or(Value::Null, |l| Value::Array(l.iter().map(lock).collect())),
            "fileKey" => {
                let path = world.file_key_path(step["path"].as_str().expect("path"));
                source.file_key(&path).map_or(Value::Null, Value::from)
            }
            "unixListeners" => source.unix_listeners().map_or(Value::Null, |l| {
                Value::Array(
                    l.iter()
                        .map(|u| obj([("fileInode", num(u.file_inode))]))
                        .collect(),
                )
            }),
            "pidNamespace" => source.pid_namespace().map_or(Value::Null, Value::from),
            "host" => host(&source.host()),
            other => panic!("unknown method {other}"),
        };
        results.push(result);
        tables.push(table);
    }
    results
}

fn outcome(results: Vec<Value>, commands: &RefCell<Vec<String>>) -> String {
    let commands = commands
        .borrow()
        .iter()
        .map(|c| Value::from(c.as_str()))
        .collect();
    squeal_json::to_string(&obj([
        ("results", Value::Array(results)),
        ("commands", Value::Array(commands)),
    ]))
}

/// The command line a runner was asked for, as the generator's fake joins it.
fn joined(command: &str, args: &[&str]) -> String {
    std::iter::once(command)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ")
}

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

/// A zone the golden recorded: its offsets over a window, refused outside it.
struct RecordedZone {
    from: f64,
    to: f64,
    offsets: Vec<(f64, f64)>,
}

impl Zone for RecordedZone {
    fn offset_ms(&self, t: f64) -> f64 {
        assert!(
            self.from <= t && t < self.to,
            "instant {t} outside the recorded zone"
        );
        self.offsets
            .iter()
            .rev()
            .find(|(since, _)| *since <= t)
            .expect("an offset")
            .1
    }
}

struct GoldenOs {
    os: Value,
    cpus: Rc<RefCell<Vec<CpuMs>>>,
}

fn cpus_of(v: &Value) -> Vec<CpuMs> {
    let at = |c: &Value, k: &str| number(&c[k]);
    v.as_array()
        .expect("cpus")
        .iter()
        .map(|c| CpuMs {
            user: at(c, "user"),
            nice: at(c, "nice"),
            sys: at(c, "sys"),
            idle: at(c, "idle"),
            irq: at(c, "irq"),
        })
        .collect()
}

impl DarwinOs for GoldenOs {
    fn loadavg(&self) -> Vec<f64> {
        self.os["loadavg"]
            .as_array()
            .expect("loadavg")
            .iter()
            .map(number)
            .collect()
    }
    fn totalmem(&self) -> f64 {
        number(&self.os["totalmem"])
    }
    fn cpus(&self) -> Vec<CpuMs> {
        self.cpus.borrow().clone()
    }
    fn available_parallelism(&self) -> f64 {
        number(&self.os["availableParallelism"])
    }
    fn uptime(&self) -> f64 {
        number(&self.os["uptime"])
    }
}

struct DarwinWorld {
    ps_command: String,
    outputs: Rc<RefCell<HashMap<String, Option<String>>>>,
    cpus: Rc<RefCell<Vec<CpuMs>>>,
}

impl World for DarwinWorld {
    fn change(&self, step: &Value) {
        match step["op"].as_str() {
            Some("set") => {
                let command = match step["command"].as_str().unwrap() {
                    "ps" => self.ps_command.clone(),
                    "vm_stat" => "vm_stat".to_owned(),
                    "sysctl" => "sysctl -n vm.swapusage".to_owned(),
                    other => panic!("no command {other}"),
                };
                self.outputs
                    .borrow_mut()
                    .insert(command, step["output"].as_str().map(str::to_owned));
            }
            Some("cpus") => *self.cpus.borrow_mut() = cpus_of(&step["cpus"]),
            other => panic!("a macOS case has no {other:?} step"),
        }
    }

    fn file_key_path(&self, path: &str) -> PathBuf {
        Path::new(path).to_owned()
    }

    fn uid(&self, uid: Option<f64>) -> Value {
        opt(uid)
    }
}

fn darwin_case(header: &Value, input: &Value, zone: Box<dyn Zone>) -> String {
    let ps_command = header["constants"]["PS_COMMAND"]
        .as_str()
        .unwrap()
        .to_owned();
    let recorded = &input["outputs"];
    let outputs: HashMap<String, Option<String>> = [
        (ps_command.clone(), "ps"),
        ("vm_stat".to_owned(), "vm_stat"),
        ("sysctl -n vm.swapusage".to_owned(), "sysctl"),
    ]
    .into_iter()
    .map(|(line, key)| (line, recorded[key].as_str().map(str::to_owned)))
    .collect();
    let outputs = Rc::new(RefCell::new(outputs));
    let cpus = Rc::new(RefCell::new(cpus_of(&input["os"]["cpus"])));
    let commands = Rc::new(RefCell::new(Vec::new()));
    let (run_outputs, log) = (Rc::clone(&outputs), Rc::clone(&commands));
    let run = move |command: &str, args: &[&str]| {
        let line = joined(command, args);
        log.borrow_mut().push(line.clone());
        run_outputs
            .borrow()
            .get(&line)
            .unwrap_or_else(|| panic!("unexpected command: {line}"))
            .clone()
    };
    let os = GoldenOs {
        os: input["os"].clone(),
        cpus: Rc::clone(&cpus),
    };
    let source = DarwinSource::new(run, os, number(&input["now"]), BoxedZone(zone));
    let world = DarwinWorld {
        ps_command,
        outputs,
        cpus,
    };
    outcome(run_steps(&source, &input["steps"], &world), &commands)
}

struct BoxedZone(Box<dyn Zone>);

impl Zone for BoxedZone {
    fn offset_ms(&self, t: f64) -> f64 {
        self.0.offset_ms(t)
    }
}

fn recorded_zone(zone: &Value) -> Box<dyn Zone> {
    Box::new(RecordedZone {
        from: number(&zone["from"]),
        to: number(&zone["to"]),
        offsets: zone["offsets"]
            .as_array()
            .expect("offsets")
            .iter()
            .map(|o| (number(&o[0]), number(&o[1])))
            .collect(),
    })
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
