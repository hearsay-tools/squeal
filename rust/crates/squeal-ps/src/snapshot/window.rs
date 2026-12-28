//! `snapshot.ts` (spec 014 D1, D4): one `squeal ps` snapshot. The window opens at the first
//! sample and every other read runs inside it; the rest of the window is waited out, and the
//! second sample closes it. The rules are TypeScript's comment, kept there. Every clock, the wait
//! and the container lister are injected.

use crate::model::checkouts::{CheckoutReads, read_checkouts};
use crate::model::containers::PsContainer;
use crate::model::discover::{Discovery, FoundDaemon, discover, locked_again};
use crate::model::held_commands::{HeldCommandModel, read_held_commands, with_permits};
use crate::model::host::{host_totals, read_pool};
use crate::model::measure::{below, measure, take_sample};
use crate::model::pids::{PidMap, PidSet, sort_numeric};
use crate::model::processes::attribute;
use crate::model::types::{Attribution, ProcessOwner, PsPlaces, PsUnknown};
use crate::model::work::{DaemonWork, read_work};
use crate::model::worktrees::read_served;
use crate::snapshot::installed::NodeVersion;
use crate::types::TableError;
use crate::{ProcessTable, PsSource};

use super::flags::flag;
use super::model::{LocksRead, PsModel, PsReading};
use super::shape::PsSnapshot;
use super::shape_of::{ShapeOptions, WindowRead, shape_of};

/// `SAMPLE_MS`: the CPU window.
pub const SAMPLE_MS: f64 = 2_000.0;

/// A container lister run beside the window (`listManagedContainers`).
pub type ContainerLister<'a> = Box<dyn FnOnce() -> Vec<PsContainer> + Send + 'a>;

/// `SnapshotOptions`, with what `psCommand` injects.
pub struct SnapshotOptions<'a> {
    pub source: &'a dyn PsSource,
    pub places: &'a PsPlaces,
    pub full: bool,
    pub repo: bool,
    pub sample_ms: f64,
    /// The epoch clock, read once at the first sample.
    pub now: &'a dyn Fn() -> f64,
    /// The monotonic clock (`performance.now`).
    pub mono: &'a dyn Fn() -> f64,
    /// Waits out the rest of the window.
    pub wait: &'a dyn Fn(f64),
    /// Lists the managed containers; `None`: the snapshot lists none, and leaves the key out.
    pub containers: Option<ContainerLister<'a>>,
    /// What `readCheckouts` reads of its process.
    pub checkouts: &'a CheckoutReads<'a>,
    /// The Node version a Codex runtime's floor is compared with, read when one is.
    pub node: NodeVersion<'a>,
}

/// `takeSnapshot`. `Err` holds the message of what TypeScript throws.
pub fn take_snapshot(o: SnapshotOptions<'_>) -> Result<PsSnapshot, String> {
    let SnapshotOptions { containers, .. } = o;
    let opts = SnapshotOptions {
        containers: None,
        ..o
    };
    std::thread::scope(|scope| {
        // Inside the window: Docker answers while the sample waits.
        let listed = containers.map(|list| scope.spawn(list));
        let snapshot = shape_window(&opts);
        let listed = listed.map(|h| h.join().unwrap_or_default());
        let mut snapshot = snapshot?;
        snapshot.containers = listed;
        Ok(snapshot)
    })
}

fn shape_window(o: &SnapshotOptions<'_>) -> Result<PsSnapshot, String> {
    let read = read_window(o).map_err(|e| e.to_string())?;
    let findings = flag(&read.model, o.node)?;
    let options = ShapeOptions {
        full: o.full,
        repo: o.repo,
    };
    let mut shape = shape_of(&read, &findings, options);
    match read_checkouts(o.places, o.repo, o.checkouts) {
        Ok(checkouts) => shape.checkouts = checkouts,
        // Spec 023 D6: a folder that cannot be read leaves the listing unknown, not the snapshot.
        Err(why) => shape
            .unknown
            .push(PsUnknown::new("checkouts", format!("not read: {why}"))),
    }
    let checkout_flags: usize = shape.checkouts.iter().map(|c| c.flags.len()).sum();
    shape.flags += checkout_flags as f64;
    shape.store_processes = read
        .model
        .discovery
        .store_processes
        .clone()
        .unwrap_or_default();
    Ok(shape)
}

fn read_window<'a>(o: &SnapshotOptions<'a>) -> Result<WindowRead<'a>, TableError> {
    let (source, places) = (o.source, o.places);
    let mut mono = || (o.mono)();
    let first = take_sample(source, None, None, &mut mono)?;
    let now = (o.now)();
    let locks = source.locks();
    let found = discover(source, &first.table, places, locks.as_deref());
    let work = read_work(source, &first.table, &found.daemons);
    let served = read_served(source, &found.daemons, locks.as_deref());
    let attribution = attribute(source, &first.table, &owners_of(&found.daemons, &work.work));
    // Spec 030 D6.1: the `squeal exec` and `squeal hold` commands that run now.
    let held = read_held_commands(source, places, &first.table, &found.daemons, now);
    let boot_time = source.boot_time();
    (o.wait)(crate::js::max_zero(
        o.sample_ms - ((o.mono)() - first.at_ms),
    ));

    let own = measured(&found, &attribution, &held.held);
    let pids = followed(&own, &work.work, &attribution);
    // The CPU reads what lies below Squeal's processes, and what was born there (D4).
    let tree = below(&first.table, &own);
    let asked: PidSet = pids.iter().chain(&tree).copied().collect();
    let since = (!tree.is_empty()).then_some(&first.table);
    let read = take_sample(source, Some(&asked.to_vec()), since, &mut mono)?;
    let costs = measure(source, &first, &read, &own);
    let locks_again = source.locks();
    let discovery = locked_again(source, &found, locks.as_deref(), locks_again.as_deref());
    let readable = [&locks, &locks_again]
        .iter()
        .filter(|l| l.is_some())
        .count();
    let daemon_pids: PidSet = discovery.daemons.iter().map(|d| d.row.pid).collect();
    let readings = vec![locks, locks_again];
    let cpus = read.host.as_ref().map_or(0.0, |h| h.cpus);
    let pool = read_pool(source, places, &daemon_pids, &readings, cpus);
    let mut second = read;
    second.table = only(&second.table, &pids);
    let live: Vec<FoundDaemon> = discovery
        .daemons
        .iter()
        .filter(|d| {
            second
                .table
                .get(d.row.pid)
                .is_some_and(|r| r.start_ticks == d.row.start_ticks)
        })
        .cloned()
        .collect();
    let again = read_work(source, &second.table, &live);
    let second_attribution = attribute(source, &second.table, &owners_of(&live, &again.work));
    let held_commands: Vec<HeldCommandModel> = with_permits(&held.held, source, places, &readings);
    let host = host_totals(
        first.host.as_ref().expect("a sample reads the host"),
        second.host.as_ref().expect("a sample reads the host"),
    );
    let mut unknown = discovery.unknown.clone();
    unknown.extend(work.unknown);
    unknown.extend(served.unknown);
    unknown.extend(held.unknown);
    unknown.extend(again.unknown);
    unknown.extend(blind(&first.table, &tree));
    let locks_read = match readable {
        2 => LocksRead::Both,
        1 => LocksRead::One,
        _ => LocksRead::None,
    };
    let model = PsModel {
        now,
        places,
        source,
        locks_read,
        discovery,
        first: PsReading {
            sample: first,
            work: work.work,
            attribution,
        },
        second: PsReading {
            sample: second,
            work: again.work,
            attribution: second_attribution,
        },
        pool,
        held_commands,
    };
    Ok(WindowRead {
        model,
        host,
        costs,
        served: served.served,
        boot_time,
        unknown,
    })
}

/// D4 on a source without children's times (D10): a process that ends in the window adds none.
fn blind(table: &ProcessTable, pids: &[f64]) -> Vec<PsUnknown> {
    if !pids
        .iter()
        .any(|pid| table.get(*pid).is_some_and(|r| r.child_ticks.is_none()))
    {
        return Vec::new();
    }
    let why = "a lower bound: the source reads no children's CPU on this platform (D10), so a process that ends in the window adds none";
    vec![PsUnknown::new("squeal cpuPct", why)]
}

/// `ownersOf`: the live daemons, each with the token and tiers of the work read as its own.
fn owners_of(daemons: &[FoundDaemon], work: &PidMap<DaemonWork>) -> Vec<ProcessOwner> {
    daemons
        .iter()
        .map(|d| {
            let own = work.get(d.row.pid);
            ProcessOwner {
                pid: d.row.pid,
                native: d.is_native(),
                token: own.and_then(|w| w.token.clone()),
                tiers: own.map_or_else(Vec::new, |w| w.tiers.clone()),
            }
        })
        .collect()
}

/// `measured`: the daemons, their test processes and descendants, their runner hosts, and the
/// local held commands' processes.
fn measured(
    discovery: &Discovery,
    attribution: &Attribution,
    held: &[HeldCommandModel],
) -> Vec<f64> {
    let mut pids = PidSet::new();
    for d in &discovery.daemons {
        pids.insert(d.row.pid);
    }
    for p in &attribution.processes {
        pids.insert(p.pid);
        for pid in &p.descendants {
            pids.insert(*pid);
        }
    }
    for h in attribution.hosts.iter().flatten() {
        pids.insert(h.pid);
    }
    for h in held
        .iter()
        .filter(|h| h.placement.as_deref() != Some("remote"))
    {
        for pid in &h.pids {
            pids.insert(*pid);
        }
    }
    pids.to_vec()
}

/// `followed`: what the second sample reads, in pid order.
fn followed(own: &[f64], work: &PidMap<DaemonWork>, attribution: &Attribution) -> Vec<f64> {
    let mut pids: PidSet = own.iter().copied().collect();
    for u in &attribution.unowned {
        pids.insert(u.pid);
    }
    for w in work.values() {
        for c in &w.consumers {
            if let Some(h) = &c.harness {
                pids.insert(h.pid);
            }
        }
    }
    let mut pids = pids.to_vec();
    sort_numeric(&mut pids);
    pids
}

/// `only`: the rows of `pids`.
fn only(table: &ProcessTable, pids: &[f64]) -> ProcessTable {
    let mut kept = ProcessTable::new();
    for pid in pids {
        if let Some(row) = table.get(*pid) {
            kept.insert(row.clone());
        }
    }
    kept
}
