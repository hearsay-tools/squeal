//! 032-386: the hosted width proof for 371 and 376 together. The real
//! clone pool with its host bridge (`Capacity::with_host`), the real 359
//! host policy behind a fake agent, the routed engine and the fake SSH peer.
//! Four Vitest files whose local table says floor 2 and ceiling 2; the
//! execution host's permanent cap is 1 (host slots or the project's).
//!
//! What is counted: the `workers` option each runner host receives (`here`
//! is the local launch, `there` the destination), the clone charge and the
//! host leases. The fake peer starts no Vitest workers, so these tests say
//! nothing about the processes a real Vitest run starts at that option.
use super::*;
use squeal_scheduler::Ask;
use squeal_scheduler::capacity::{
    Admission, Answer, Capacity, Exchange, Limits, Notice, Purpose, Reply, Root, Usage, host,
};
use std::collections::BTreeMap;
use std::time::Instant;

#[path = "hosted/agent.rs"]
mod agent;
#[path = "hosted/cases.rs"]
mod cases;
#[path = "hosted/unheld.rs"]
mod unheld;
#[path = "hosted/w7.rs"]
mod w7;
use agent::Agent;

const FILES: [&str; 4] = ["a.test.mjs", "b.test.mjs", "c.test.mjs", "d.test.mjs"];
/// Wall-clock origin of the host policy (marks are wall time, never monotonic).
const WALL: i64 = 1_800_000_000_000;

/// Where the permanent cap of one comes from.
#[derive(Clone, Copy, Debug)]
enum Cap {
    /// `capacity.hostSlots` 1.
    Host,
    /// 8 host slots, the project's cap 1.
    Project,
    /// 2 host slots and no project cap: one is temporary pressure.
    Two,
}
fn config(cap: Cap) -> host::Config {
    let (host_slots, project) = match cap {
        Cap::Host => (1, None),
        Cap::Project => (8, Some(1)),
        Cap::Two => (2, None),
    };
    host::Config {
        id: "me".into(),
        host_slots,
        cpus: 8,
        background_share: 0.75,
        project: project.map(|slots| host::Project {
            id: "p".into(),
            slots,
        }),
        log: false,
    }
}

/// The table both peer sides start with: project `""` at floor and ceiling.
fn table(ceiling: i64, floor: i64) -> Value {
    object! {"projects"=>array![object!{"project"=>"","ceiling"=>ceiling,"floor"=>floor,"group"=>0}]}
}
fn vitest(t: &Scratch, extra: &str) {
    t.write(
        "squeal.config.json",
        &format!(r#"{{"coverage":{{"enabled":false}},"baseline":{{"onStart":"lookup-then-run-missing"}}{extra}}}"#),
    );
}
/// Four Vitest files, traced, with `more` peer settings.
fn peer(t: &Scratch, more: Value) -> Value {
    vitest(t, "");
    for f in &FILES[1..] {
        t.write(f, "export default 1;");
    }
    let base = object! {"files"=>FILES.to_vec(), "widths"=>table(2, 2), "trace"=>true};
    let Value::Object(mut v) = base else {
        unreachable!()
    };
    if let Value::Object(more) = more {
        for (k, x) in more.iter() {
            v.insert(k.clone(), x.clone());
        }
    }
    v.into()
}
fn entry(planning: &str, loss: &str) -> Value {
    let Value::Object(mut v) = lane("box", loss) else {
        unreachable!()
    };
    v.insert("planning", planning);
    v.into()
}
fn calls(t: &Scratch) -> String {
    fs::read_to_string(t.0.join("calls")).unwrap_or_default()
}
/// The peer's lines after ` <word> `, in order.
fn said(t: &Scratch, word: &str) -> Vec<String> {
    let word = format!(" {word} ");
    calls(t)
        .lines()
        .filter_map(|l| l.split_once(&word).map(|(_, a)| a.to_owned()))
        .collect()
}
fn admits(t: &Scratch) -> Vec<String> {
    said(t, "admit")
}
/// `<side> <lane> workers=<n> <files>` for every run either side received.
fn runs(t: &Scratch) -> Vec<String> {
    said(t, "ran")
}
fn local(n: usize) -> Usage {
    Usage {
        local: n,
        reserved: 0,
        unleased: 0,
    }
}

/// One registration driven as the daemon drives its owner, then one agent
/// round, every 4 ms on one monotonic origin.
struct Owner {
    pool: Capacity,
    seat: Admission,
    agent: Agent,
    origin: Instant,
    now: u64,
    asks: Vec<Ask>,
    /// Clone usage and host permits held while the last result was pending.
    at_result: Option<(Usage, usize)>,
}
impl Owner {
    /// `limits` false: the daemon has not registered the root's widths yet.
    fn new(cap: Cap, limits: bool) -> Self {
        let (pool, ex) = Capacity::with_host(4.try_into().unwrap(), 2.try_into().unwrap());
        let seat = pool.register().unwrap();
        let mut agent = Agent::new(ex, cap);
        if limits {
            agent.limits(seat.root());
        }
        Self {
            pool,
            seat,
            agent,
            origin: Instant::now(),
            now: 0,
            asks: vec![],
            at_result: None,
        }
    }
    fn step(&mut self, e: &mut WorktreeEngine) -> Option<ResultBatch> {
        std::thread::sleep(Duration::from_millis(4));
        self.now = self.origin.elapsed().as_millis() as u64;
        let now = self.now;
        let asks = &mut self.asks;
        let mut turn = self.seat.turn(now);
        let stepped = e.step_with(
            now,
            1000 + now as i64,
            |ask| {
                asks.push(ask);
                turn.offer(ask)
            },
            |_| {},
        );
        turn.finish(e.active_tiers());
        stepped.unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let mut batch = None;
        if let Some((token, write)) = e.pending() {
            if let Write::Results(b) = write {
                batch = Some(b.clone());
                self.at_result = Some((self.pool.usage(), self.agent.held()));
            }
            e.ack(token).unwrap();
            self.seat.turn(now).interrupted(e.active_tiers());
        }
        self.agent.round(now);
        batch
    }
    /// The run comes back from the destination: its files are queued again,
    /// nothing is charged and nothing has asked for a permit yet (032-551).
    fn returned(&mut self, t: &Scratch, e: &mut WorktreeEngine) {
        let b = self.next(t, e);
        assert_eq!(b.end, End::Cancelled, "{b:?}");
        let queued = |f: &squeal_engine::outcomes::FileOutcome| f.decision == Decision::Cancelled;
        assert!(b.files.iter().all(queued), "{b:?}");
        assert_eq!(self.at_result, Some((local(0), 0)));
        assert!(self.asks.is_empty() && self.agent.demands.is_empty());
        assert!(!runs(t).iter().any(|r| r.starts_with("here")));
    }
    /// Results until every file has one; each file at most once.
    fn all(&mut self, t: &Scratch, e: &mut WorktreeEngine) -> Vec<ResultBatch> {
        let mut seen = std::collections::BTreeSet::new();
        let mut batches = vec![];
        let start = Instant::now();
        while seen.len() < FILES.len() {
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "{batches:?}\n{}",
                calls(t)
            );
            if let Some(b) = self.step(e) {
                for f in &b.files {
                    assert_eq!(f.decision, Decision::Accepted, "{b:?}\n{}", calls(t));
                    assert!(seen.insert(f.file.path.clone()), "twice: {b:?}");
                }
                batches.push(b);
            }
        }
        batches
    }
    /// The next result, failing with the peer's calls after 12 s.
    fn next(&mut self, t: &Scratch, e: &mut WorktreeEngine) -> ResultBatch {
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(12), "{}", calls(t));
            if let Some(b) = self.step(e) {
                return b;
            }
        }
    }
    /// Steps for `ms` while nothing may finish.
    fn idle(&mut self, t: &Scratch, e: &mut WorktreeEngine, ms: u64) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(ms) {
            assert!(self.step(e).is_none(), "{}", calls(t));
        }
    }
    /// Steps until `ready`, failing with the peer's calls after 12 s.
    fn until(&mut self, t: &Scratch, e: &mut WorktreeEngine, mut ready: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        while !ready(self) {
            assert!(start.elapsed() < Duration::from_secs(12), "{}", calls(t));
            assert!(self.step(e).is_none(), "{}", calls(t));
        }
    }
    fn usage(&self) -> Usage {
        self.pool.usage()
    }
}

/// One completed tier of all four files, each accepted once: no unknown
/// or split. Callers that never cancel check the peer saw no cancel.
fn whole(t: &Scratch, batches: &[ResultBatch]) {
    assert_eq!(batches.len(), 1, "{batches:?}\n{}", calls(t));
    assert_eq!(batches[0].end, End::Completed, "{batches:?}");
    assert_eq!(batches[0].files.len(), 4, "{batches:?}");
}
fn uncancelled(t: &Scratch, batches: &[ResultBatch]) {
    whole(t, batches);
    assert!(!calls(t).contains("cancel"), "{}", calls(t));
}
