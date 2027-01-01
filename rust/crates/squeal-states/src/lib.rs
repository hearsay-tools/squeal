//! The states sections of `status --json` (spec 032 D10, Slice 1b, row 032-13): the header and
//! every section derived from the worktree's states, keys, runs and retries, as TypeScript's
//! `snapshot()` builds them (`src/core/status/snapshot.ts` :192).
//!
//! [`states_sections`] reads them in the caller's read transaction ([`squeal_store::read`]) and
//! returns the states, keys and one JSON object, omitting the same optional sections as TypeScript.
//! [`Inputs`] supplies the worktree and latest revision, daemon view, host load, policy facts
//! and probes of processes and slot permits.
//! `test/contracts/status-states/README.md` maps each section to its TypeScript
//! function.

mod checkpoint;
mod claims;
mod commit;
pub mod counted;
pub mod counts;
mod failures;
mod focused;
pub use frame::test_file_frame;
mod frame;
mod group_lane;
pub mod header;
mod holds;
pub mod input;
mod js;
pub mod lanes;
pub mod model;
mod outstanding;
mod pending;
mod pending_file;
pub mod policy_facts;
mod published;
mod queue;
pub mod reads;
mod remote;
pub mod results;
mod retries;
mod slot;
mod standing;
mod standing_facts;
mod standing_groups;
pub mod states;
mod text;
mod unknown;
mod unsaved;
mod waits;
mod yield_row;

use std::collections::HashSet;

pub use squeal_code::Collation;
use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

pub use claims::claimant_of;
pub use commit::commit_line;
pub use failures::{ScratchFailures, Witness, known_failure, known_failures};
pub use group_lane::group_lane;
pub use holds::read_holds;
pub use input::{
    DaemonView, Group, HarnessProcess, HeldPermit, HostLoad, Inputs, PolicyView, Probes, SlowFacts,
};
pub use policy_facts::PolicyFacts;
pub use queue::{NEWEST_RUN, QUEUE_UNKNOWN, Queue, newest_run};
pub use results::FingerprintRules;
pub use unsaved::{LAST_RUN_ROWS, last_run_key, last_run_sum, unsaved_run};

/// One attempt's sections and the data behind them. Imports, runtime and unknown files borrow
/// these same keys. The unknown-file projection also borrows the grouped and notable states.
pub struct StatesSections {
    pub json: Object,
    pub states: states::WorktreeStates,
    pub keys: Vec<model::KeyRow>,
    /// Whether a file with no pending phase is surely not queued.
    pub queue_known: bool,
}

/// The states sections of the worktree `inputs.worktree_id`, as `snapshot()` makes them, in the
/// caller's read transaction.
pub fn states_sections(
    s: &Snapshot<'_>,
    inputs: &Inputs<'_>,
    collation: &Collation,
) -> Result<StatesSections, StoreError> {
    let wt = inputs.worktree_id;
    let row = inputs.worktree;
    let mut states = states::read_worktree_states(s, wt)?;
    let mut keys = reads::key_rows(s, wt)?;
    let queue = inputs.queue.mark(s, wt, &mut states, &mut keys)?;
    let inputs = &Inputs {
        queue: &queue,
        ..*inputs
    };
    let live_started = row
        .and_then(|w| w.daemon.as_ref())
        .filter(|_| inputs.daemon.alive())
        .map(|d| d.started_at);
    let runs = match live_started {
        Some(started) => reads::runs_in_flight(s, wt, started)?,
        None => Vec::new(),
    };
    let held: HashSet<String> = runs
        .iter()
        .flat_map(|run| run.test_files.iter().map(model::TestFileRef::id))
        .collect();
    let holds = match row {
        Some(w) => {
            // A native registration has no legacy daemon row. Its transaction
            // clears any previous merge hold before this owner can be live.
            let start = live_started.or_else(|| inputs.daemon.alive().then_some(w.registered_at));
            holds::read_holds(s, wt, start, inputs.now, inputs.probes)?
        }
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
    let at = row.map_or(inputs.root, |w| w.root.as_str());
    let slow_slot = slot::slow_slot(s, inputs, at, &header.json)?;
    let retries = retries::read_retries(s)?;
    let pending_retries = pending::pending_retries(&retries, &keys, &load, &runs);

    let mut o = Object::new();
    o.insert("header", Value::Object(header.json.clone()));
    if !holds.is_empty() {
        o.insert("holds", holds.clone());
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
    if let Some(checkpoint) = &checkpoint {
        o.insert("checkpoint", checkpoint.clone());
    }
    if let Some(pending) = &pending_retries {
        o.insert("pendingRetries", pending.clone());
    }
    if inputs.daemon.alive() {
        o.insert("runsOpen", runs.len() as i64);
    }
    // `readPolicy(at)`: a root the inputs hold no policy of reads as one with no config file.
    let no_policy = outstanding::NoPolicy::default();
    let policy = (inputs.policy)(at);
    let reads = standing::Reads {
        wt,
        now: inputs.now,
        policy: policy.as_deref().unwrap_or(&no_policy),
        states: &states,
        keys: &keys,
        header: &header.json,
        runs: &runs,
        started_at: live_started,
        // A native daemon records no start here and clears its own row.
        waits_since: live_started.or(inputs.daemon.alive().then_some(0)),
        holds: &holds,
        slow_slot: slow_slot.as_ref(),
        retries: &retries,
        load: &load,
        queue_known: inputs.queue.known(header.revision),
        queue: inputs.queue,
        revision: header.revision,
    };
    let outstanding = outstanding::OutstandingReads {
        reads: &reads,
        daemon: inputs.daemon,
        pending_retries: pending_retries.as_ref(),
        checkpoint: checkpoint.as_ref(),
    };
    o.insert(
        "outstanding",
        outstanding::outstanding_of(s, &outstanding, collation)?,
    );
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
    Ok(StatesSections {
        json: o,
        states,
        keys,
        queue_known: inputs.queue.known(header.revision),
    })
}
