//! The host probes on the machine as it is now, for `test/contracts/host-probes/`: reads one JSON
//! array of queries on stdin and prints one JSON array of answers, each as TypeScript's function
//! returns it (`null` where it throws). The environment is this process's.
//!
//! Queries: `{"op":"load"}`, `{"op":"pidNamespace"}`, `{"op":"harnessGone","process":{..}}`,
//! `{"op":"pidRuns","pid":n}`, `{"op":"heldPermits","dir","permits","group"}`,
//! `{"op":"slowSlotPermits","commonDir":s|null,"permits"}`, `{"op":"readRecord","path"}`.

use std::io::Read;

use squeal_json::{Object, Value};
use squeal_presence::host::{HostProbes, host_load, pid_namespace, read_record};
use squeal_states::{HarnessProcess, HeldPermit, Probes};

fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).expect("stdin");
    let queries = squeal_json::parse(&input).expect("a JSON array of queries");
    let answers: Vec<Value> = queries
        .as_array()
        .expect("a JSON array of queries")
        .iter()
        .map(answer)
        .collect();
    println!("{}", squeal_json::to_string(&Value::Array(answers)));
}

fn answer(query: &Value) -> Value {
    let probes = HostProbes::new(query["commonDir"].as_str());
    match query["op"].as_str() {
        Some("load") => {
            let load = host_load();
            squeal_json::object! {
                "oneMinute" => load.one_minute.map_or(Value::Null, Value::Real),
                "cpus" => load.cpus,
            }
        }
        Some("pidNamespace") => pid_namespace().map_or(Value::Null, Value::from),
        Some("harnessGone") => {
            let record = query["process"].clone();
            let pid = record["pid"].as_i64().unwrap_or(-1);
            Value::Bool(probes.harness_gone(&HarnessProcess { pid, record }))
        }
        Some("pidRuns") => Value::Bool(probes.pid_runs(query["pid"].as_i64().expect("a pid"))),
        Some("heldPermits") => permits(probes.held_permits(
            query["dir"].as_str().expect("a dir"),
            number(&query["permits"]),
            query["group"].as_str().expect("a group"),
        )),
        Some("slowSlotPermits") => permits(probes.slow_slot_permits(number(&query["permits"]))),
        Some("readRecord") => read_record(std::path::Path::new(
            query["path"].as_str().expect("a path"),
        )),
        other => panic!("unknown query {other:?}"),
    }
}

fn number(value: &Value) -> f64 {
    match *value {
        Value::Int(n) => n as f64,
        Value::Real(x) => x,
        _ => panic!("not a number: {value:?}"),
    }
}

/// `HeldPermit[]` without the file name, which the Rust type does not carry; `null` for `None`.
fn permits(held: Option<Vec<HeldPermit>>) -> Value {
    let Some(held) = held else {
        return Value::Null;
    };
    Value::Array(
        held.into_iter()
            .map(|p| {
                let mut o = Object::new();
                o.insert("record", p.record);
                o.insert("unknown", p.unknown);
                Value::Object(o)
            })
            .collect(),
    )
}
