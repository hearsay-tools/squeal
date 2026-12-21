//! Replays `scenarios.json` through the Rust policy with a simulated pool
//! directory, observing what `oracle.mjs` observes of the TypeScript pool.

use super::codec::{count, num, parse_mark, write_mark};
use squeal_json::{Value, object};
use squeal_scheduler::capacity::host::{
    Config, EditId, HostCpu, Kind, Lane, LeaseId, Mark, Pool, Project, Refusal, TreeCpu, Update,
    fresh,
};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

pub const BASE: i64 = 1_800_000_000_000;

#[derive(Default)]
pub(super) struct Src {
    pub(super) tree: VecDeque<Option<f64>>,
    pub(super) host: VecDeque<Option<f64>>,
    pub(super) reads: [i64; 3],
}

struct Tree(Arc<Mutex<Src>>);
impl TreeCpu for Tree {
    fn read(&mut self) -> Option<f64> {
        let mut s = self.0.lock().unwrap();
        s.reads[0] += 1;
        s.tree.pop_front().flatten()
    }
    fn reset(&mut self) {
        self.0.lock().unwrap().reads[2] += 1;
    }
}
struct Host(Arc<Mutex<Src>>);
impl HostCpu for Host {
    fn read(&mut self) -> Option<f64> {
        let mut s = self.0.lock().unwrap();
        s.reads[1] += 1;
        s.host.pop_front().flatten()
    }
}

pub(super) struct Sim {
    pub(super) pool: Pool,
    pub(super) src: Arc<Mutex<Src>>,
    pub(super) leases: Vec<LeaseId>,
    pub(super) edits: Vec<Option<EditId>>,
    pub(super) permits: BTreeMap<LeaseId, Vec<usize>>,
    pub(super) log: Vec<String>,
}

#[derive(Default)]
pub(super) struct Dir {
    /// File name to text and wall-clock mtime.
    pub(super) files: BTreeMap<String, (String, i64)>,
    /// Permit index to holder: `None` foreign, `Some(pool)`.
    pub(super) permits: BTreeMap<usize, Option<usize>>,
}

pub(super) fn own_file(id: &str) -> String {
    format!("pool.mark.@{id}")
}

impl Dir {
    /// TS `readMarks` for `own` at `now`; the file order stands in for readdir's.
    pub(super) fn marks(&self, own: &str, now: i64) -> Vec<Mark> {
        self.files
            .iter()
            .filter(|(name, _)| {
                name.starts_with("pool.mark.") && !name.ends_with(".tmp") && **name != own_file(own)
            })
            .filter(|(_, (_, mtime))| fresh(*mtime, now))
            .filter_map(|(_, (text, _))| parse_mark(text))
            .filter(|m| m.id != own)
            .collect()
    }
    pub(super) fn apply(&mut self, id: &str, update: Option<Update>, now: i64) {
        match update {
            Some(Update::Write(m)) => {
                self.files.insert(own_file(id), (write_mark(&m), now));
            }
            Some(Update::Clear) => {
                self.files.remove(&own_file(id));
            }
            None => {}
        }
    }
}

pub(super) fn lane(v: &Value) -> Lane {
    if v.as_str() == Some("slow") {
        Lane::Slow
    } else {
        Lane::Fast
    }
}
pub(super) fn kind(v: &Value) -> Kind {
    if v.as_str() == Some("backlog") {
        Kind::Backlog
    } else {
        Kind::Checkpoint
    }
}

/// One scenario's observations, one per step, as `oracle.mjs` prints them.
pub fn replay(s: &Value) -> Vec<Value> {
    let mut dir = Dir::default();
    let slots = s["pools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| count(&p["hostSlots"]).unwrap())
        .max()
        .unwrap();
    let mut sims: Vec<Sim> = s["pools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let src = Arc::new(Mutex::new(Src::default()));
            let project = (!p["project"].is_null()).then(|| Project {
                id: p["project"]["id"].as_str().unwrap().to_owned(),
                slots: count(&p["project"]["slots"]).unwrap(),
            });
            let config = Config {
                id: p["id"].as_str().unwrap().to_owned(),
                host_slots: count(&p["hostSlots"]).unwrap(),
                cpus: count(&p["cpus"]).unwrap(),
                background_share: num(&p["share"]).unwrap(),
                project,
                log: p["log"].as_bool() == Some(true),
            };
            let tree: Option<Box<dyn TreeCpu + Send>> =
                (p["tree"].as_bool() == Some(true)).then(|| Box::new(Tree(src.clone())) as _);
            let host: Option<Box<dyn HostCpu + Send>> =
                (p["host"].as_bool() == Some(true)).then(|| Box::new(Host(src.clone())) as _);
            Sim {
                pool: Pool::new(config, tree, host, BASE),
                src,
                leases: vec![],
                edits: vec![],
                permits: BTreeMap::new(),
                log: vec![],
            }
        })
        .collect();
    let mut out = Vec::new();
    for step in s["steps"].as_array().unwrap() {
        let now = BASE + step["at"].as_i64().unwrap();
        let p = count(&step["pool"]).unwrap_or(0);
        let result = super::steps::run_step(&mut dir, &mut sims, p, step, now);
        out.push(observe(&dir, &mut sims, slots, result));
    }
    out
}

fn observe(dir: &Dir, sims: &mut [Sim], slots: usize, result: Value) -> Value {
    let held: Vec<i64> = (0..slots)
        .filter(|i| dir.permits.contains_key(i))
        .map(|i| i as i64)
        .collect();
    let pools: Vec<Value> = sims.iter_mut().map(|sim| {
        let id = sim.pool.config().id.clone();
        let gate = sim.pool.gate().map(|g| object! {
            "busyCores" => g.busy_cores, "cpus" => g.cpus as i64, "hostSlots" => g.host_slots as i64, "grants" => g.grants as i64,
        });
        let refusal = sim.pool.refusal().map(|r| match r { Refusal::Ceiling => "ceiling", Refusal::Share => "share", Refusal::Queue => "queue" });
        let reads = sim.src.lock().unwrap().reads;
        object! {
            "mark" => dir.files.get(&own_file(&id)).map(|f| f.0.clone()),
            "gate" => gate,
            "refusal" => refusal,
            "ticking" => sim.pool.ticking(),
            "reads" => reads.to_vec(),
            "log" => std::mem::take(&mut sim.log),
        }
    }).collect();
    object! { "result" => result, "held" => held, "pools" => pools }
}
