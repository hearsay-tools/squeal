//! 032-365: the in-memory exchange between clone admission and a fake host
//! agent. Controlled monotonic clocks; no thread except where named.
use squeal_scheduler::capacity::host;
use squeal_scheduler::capacity::{
    Admission, Answer, Back, Capacity, Decision, Entitlement, Exchange, Limits, Notice, Purpose,
    Reply, Root,
};
use squeal_scheduler::*;

#[path = "capacity_bridge/agent.rs"]
mod agent;
#[path = "capacity_bridge/analysis.rs"]
mod analysis;
#[path = "capacity_bridge/answers.rs"]
mod answers;
#[path = "capacity_bridge/expiry.rs"]
mod expiry;
#[path = "capacity_bridge/fallback.rs"]
mod fallback;
#[path = "capacity_bridge/floor.rs"]
mod floor;
#[path = "capacity_bridge/lifetimes.rs"]
mod lifetimes;
#[path = "capacity_bridge/planner.rs"]
mod planner;
#[path = "capacity_bridge/returns.rs"]
mod returns;
#[path = "capacity_bridge/unheld.rs"]
mod unheld;
#[path = "capacity_bridge/wake.rs"]
mod wake;

fn hosted(limit: usize) -> (Capacity, Exchange) {
    Capacity::with_host(limit.try_into().unwrap(), 8.try_into().unwrap())
}

fn ask(kind: Kind, want: usize, least: usize) -> Ask {
    Ask {
        lane: Lane(0),
        kind,
        want,
        least,
        pool: PoolAsk::of(kind),
    }
}

fn work(path: u32) -> Work {
    Work::new(
        FileId { project: 0, path },
        format!("key-{path}"),
        1,
        Lane(0),
    )
}

fn tier(kind: Kind, allocation: Allocation, files: u32) -> Tier {
    Tier {
        id: RunId(1),
        lane: Lane(0),
        kind,
        files: (0..files).map(|p| work(p).id).collect(),
        allocation,
        started_at: 0,
        estimated_end: 0.0,
        deadline: None,
        pool: PoolAsk::of(kind),
        many: false,
    }
}

/// The only demand in one poll: (root, generation, purpose, ask).
fn demand(exchange: &mut Exchange, now: u64) -> (Root, u64, Purpose, host::Ask) {
    let found: Vec<_> = exchange
        .poll(now)
        .into_iter()
        .filter_map(|n| match n {
            Notice::Demand {
                root,
                generation,
                purpose,
                ask,
            } => Some((root, generation, purpose, ask)),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0]
}

/// A pending backlog offer, staged by the agent with `grant` under `token`.
/// Returns the demand's generation.
fn staged(
    a: &mut Admission,
    exchange: &mut Exchange,
    now: u64,
    want: usize,
    grant: usize,
    token: u64,
) -> u64 {
    let mut turn = a.turn(now);
    let pending = turn.offer(ask(Kind::Backlog, want, 1)).unwrap();
    assert!(pending.wait && pending.workers == 0, "{pending:?}");
    assert_eq!(turn.finish(None).retry_at, Some(now + 25));
    let (root, generation, purpose, _) = demand(exchange, now + 1);
    assert_eq!((root, purpose), (a.root(), Purpose::Planner));
    assert_eq!(
        exchange.staged(now + 2, root, generation, token, grant),
        Reply::Installed
    );
    generation
}
