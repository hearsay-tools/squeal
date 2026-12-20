//! The macOS cases' world: recorded outputs, `node:os` values and a recorded zone.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use squeal_json::Value;
use squeal_ps::{CpuMs, DarwinOs, DarwinSource, Zone};

use super::steps::{World, joined, outcome, run_steps};
use super::{number, opt, output_text};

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
    fn change(&self, index: usize, step: &Value) {
        match step["op"].as_str() {
            Some("set") => {
                let command = match step["command"].as_str().unwrap() {
                    "ps" => self.ps_command.clone(),
                    "vm_stat" => "vm_stat".to_owned(),
                    "sysctl" => "sysctl -n vm.swapusage".to_owned(),
                    other => panic!("no command {other}"),
                };
                let output = output_text(step, "output", &format!("input.steps[{index}].output"));
                self.outputs.borrow_mut().insert(command, output);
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

pub fn darwin_case(header: &Value, input: &Value, zone: Box<dyn Zone>) -> String {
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
    .map(|(line, key)| {
        let output = output_text(recorded, key, &format!("input.outputs.{key}"));
        (line, output)
    })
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

pub fn recorded_zone(zone: &Value) -> Box<dyn Zone> {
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

/// One native process, as printed by ps and (when available) lsof.
pub fn native(uid: f64, command: &str, files: Option<String>) -> DarwinSource {
    native_with_children(uid, command, files, &[])
}

pub fn native_with_children(
    uid: f64,
    command: &str,
    files: Option<String>,
    children: &[&str],
) -> DarwinSource {
    let mut line = format!("42 1 42 {uid} 0 0:00.01 1024 Tue Oct 20 10:23:45 2026 {command}\n");
    for (i, child) in children.iter().enumerate() {
        let pid = i + 43;
        line.push_str(&format!(
            "{pid} 42 42 {uid} 0 0:00.01 512 Tue Oct 20 10:23:46 2026 {child}\n"
        ));
    }
    let os = GoldenOs {
        os: squeal_json::parse(
            r#"{"loadavg":[0,0,0],"totalmem":10000000,"availableParallelism":1,"uptime":1000}"#,
        )
        .unwrap(),
        cpus: Rc::default(),
    };
    DarwinSource::new(
        move |cmd, _| match cmd {
            "env" => Some(line.clone()),
            "/usr/sbin/lsof" => files.clone(),
            _ => None,
        },
        os,
        1_792_500_000_000.,
        squeal_ps::LocalZone,
    )
}

pub fn snapshot(
    source: &dyn squeal_ps::PsSource,
    places: &squeal_ps::model::types::PsPlaces,
) -> squeal_ps::snapshot::shape::PsSnapshot {
    use squeal_ps::model::checkouts::{CheckoutReads, marker::LeaseHost};
    use squeal_ps::snapshot::{SnapshotOptions, take_snapshot};
    let clock = std::cell::Cell::new(0.);
    take_snapshot(SnapshotOptions {
        source,
        places,
        full: false,
        repo: false,
        sample_ms: 2000.,
        now: &|| 1_792_500_000_000.,
        mono: &|| clock.get(),
        wait: &|ms| clock.set(ms),
        containers: None,
        node: &|| None,
        checkouts: &CheckoutReads {
            xdg_cache_home: None,
            home_dir: &String::new,
            compare: &str::cmp,
            host: LeaseHost {
                namespace: None,
                stat: &|_| Ok(None),
                signal: &|_| unreachable!(),
            },
        },
    })
    .unwrap()
}
