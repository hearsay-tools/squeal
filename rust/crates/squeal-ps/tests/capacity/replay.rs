//! A scenario replayed through `CloneCpu`: one observation per step, as `oracle.mjs` records.

use std::cell::Cell;
use std::rc::Rc;

use squeal_json::Value;
use squeal_ps::capacity::{CloneCpu, CpuWindow};

use super::fixture::Root;

/// What one step observed.
#[derive(Debug, Clone, PartialEq)]
pub enum Seen {
    Open { tree: bool, host: bool },
    Read(CpuWindow),
    Reset,
}

pub fn scenarios() -> Vec<Value> {
    squeal_json::parse(include_str!("scenarios.json"))
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

pub fn scenario(name: &str) -> Value {
    scenarios()
        .into_iter()
        .find(|s| s["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("no scenario {name}"))
}

pub fn replay(s: &Value) -> Vec<Seen> {
    replay_with(s, |_| {})
}

/// `replay`, with `after_write` called on each written `proc` directory.
pub fn replay_with(s: &Value, after_write: impl Fn(&std::path::Path)) -> Vec<Seen> {
    let root = Root::new();
    let clock = Rc::new(Cell::new(0.0));
    let mut cpu: Option<CloneCpu> = None;
    let mut seen = Vec::new();
    for step in s["steps"].as_array().unwrap() {
        clock.set(step["at"].as_i64().unwrap() as f64);
        if !step["proc"].is_null() {
            root.write(&step["proc"]);
            let proc = root.path().join("proc");
            if proc.is_dir() {
                after_write(&proc);
            }
        }
        seen.push(match step["do"].as_str().unwrap() {
            "open" => {
                let c = clock.clone();
                let pid = s["pid"].as_i64().unwrap() as u32;
                cpu = CloneCpu::open(root.path(), pid, Box::new(move || c.get()));
                Seen::Open {
                    tree: cpu.is_some(),
                    host: cpu.as_ref().is_some_and(CloneCpu::has_host),
                }
            }
            "read" => Seen::Read(cpu.as_mut().unwrap().read()),
            "reset" => {
                cpu.as_mut().unwrap().reset();
                Seen::Reset
            }
            other => panic!("unknown step {other}"),
        });
    }
    seen
}
