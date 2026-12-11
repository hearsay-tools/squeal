//! The states sections of `status --json` (spec 032 D10, Slice 1b, row 032-13): the header and
//! every section derived from the worktree's states, keys, runs and retries, as TypeScript's
//! `snapshot()` builds them (`src/core/status/snapshot.ts` :192).
//!
//! [`states_sections`] reads them in the caller's read transaction ([`squeal_store::read`]) and
//! returns one JSON object, a key per section, a section TypeScript spreads in only sometimes
//! absent when it would be. What comes from other rows or from outside the store is an argument
//! ([`Inputs`]): the daemon view, the host load, the policy facts and the probes of processes and
//! slot permits. `NOTES.md` maps each section to its TypeScript function.

mod checkpoint;
mod commit;
pub mod counts;
mod failures;
mod focused;
mod frame;
pub mod header;
mod holds;
pub mod input;
pub mod lanes;
pub mod model;
mod pending;
pub mod reads;
mod remote;
pub mod results;
mod retries;
mod slot;
pub mod states;
mod text;

use std::collections::HashSet;

use squeal_code::Collation;
use squeal_json::{Object, Value};
use squeal_store::repos::worktree;
use squeal_store::{Snapshot, StoreError};

pub use input::{
    DaemonView, Group, HarnessProcess, HeldPermit, HostLoad, Inputs, PolicyView, Probes, SlowFacts,
};
pub use results::FingerprintRules;

/// The states sections of the worktree `inputs.worktree_id`, as `snapshot()` makes them, in the
/// caller's read transaction.
pub fn states_sections(
    s: &Snapshot<'_>,
    inputs: &Inputs<'_>,
    collation: &Collation,
) -> Result<Object, StoreError> {
    let wt = inputs.worktree_id;
    let row = worktree(s, wt)?;
    let states = states::read_worktree_states(s, wt)?;
    let keys = reads::key_rows(s, wt)?;
    let live_started = row
        .as_ref()
        .and_then(|w| w.daemon.as_ref())
        .filter(|_| inputs.daemon.alive())
        .map(|d| d.started_at);
    let runs = match (&row, live_started) {
        (Some(_), Some(started)) => reads::runs_in_flight(s, wt, started)?,
        _ => Vec::new(),
    };
    let held: HashSet<String> = runs
        .iter()
        .flat_map(|run| run.test_files.iter().map(model::TestFileRef::id))
        .collect();
    let holds = match row {
        Some(_) => holds::read_holds(s, wt, live_started, inputs.now, inputs.probes)?,
        None => Vec::new(),
    };
    let header = header::read_header(s, inputs, &states, &keys, &held, collation)?;
    let checkpoint = checkpoint::open_checkpoint(s, wt, inputs.daemon)?;
    let known_failures =
        failures::known_failures(s, wt, &states.notable, header.revision, inputs.fingerprint)?;
    let validities: Vec<model::Validity> = known_failures.iter().map(|f| f.validity).collect();
    let phases = counts::pending_phases(&states, &keys, &held);
    // `once(hostLoadNow)`: the load is read at most once, and only by a section that needs it.
    let load_once = std::cell::OnceCell::new();
    let load = || *load_once.get_or_init(|| (inputs.load)());
    let focused = focused::read_focused(s, wt, &keys, &phases)?;
    let at = row.as_ref().map_or(inputs.root, |w| w.root.as_str());
    let slow_slot = slot::slow_slot(s, inputs, at, &header.json)?;
    let retries = retries::read_retries(s)?;
    let pending_retries = pending::pending_retries(&retries, &keys, &load, &runs);

    let mut o = Object::new();
    o.insert("header", Value::Object(header.json.clone()));
    if !holds.is_empty() {
        o.insert("holds", holds);
    }
    let listed = known_failures.into_iter().map(|f| Value::Object(f.json));
    o.insert("knownFailures", Value::Array(listed.collect()));
    o.insert(
        "knownFailureCounts",
        counts::known_failure_counts(&validities),
    );
    o.insert("inherited", counts::inherited(s, &states, collation)?);
    o.insert(
        "breakdown",
        counts::breakdown(&states, &keys, &held, &header.on_request),
    );
    if let Some(checkpoint) = checkpoint {
        o.insert("checkpoint", checkpoint);
    }
    if let Some(pending) = pending_retries {
        o.insert("pendingRetries", pending);
    }
    if inputs.daemon.alive() {
        o.insert("runsOpen", runs.len() as i64);
    }
    o.insert(
        "pendingTestFiles",
        counts::pending_test_files(&phases, &header.on_request, collation),
    );
    if let Some(slow_slot) = slow_slot {
        o.insert("slowSlot", slow_slot);
    }
    if !focused.is_empty() {
        o.insert("focused", focused);
    }
    Ok(o)
}
