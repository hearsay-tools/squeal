//! `slowSlot` (`slowSlotOf`, `src/core/status/slot-holders.ts`): while the live daemon's slow
//! tier waits for the slow slot, who holds its permits, longest first.

use squeal_json::{Object, Value};
use squeal_store::repos::{WorktreeRecord, worktree};
use squeal_store::{Snapshot, StoreError};

use crate::input::Inputs;
use crate::lanes::{LaneReads, SLOW_GROUP, classify_slow, lane_counts, live_activity};
use crate::model::TestFileRef;
use crate::reads::key_rows;
use crate::states::read_worktree_states;

fn time(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `slowSlotOf(store, wt, at, header, alive, now)`; `header` is the header's JSON.
pub fn slow_slot(
    s: &Snapshot<'_>,
    inputs: &Inputs<'_>,
    at: &str,
    header: &Object,
) -> Result<Option<Value>, StoreError> {
    let Some(tier) = header.get("slowTier") else {
        return Ok(None);
    };
    let waits = tier["activity"]["kind"] == "waiting" && tier["activity"]["for"] == "slot";
    if !inputs.daemon.alive() || tier["pending"] == 0 || !waits {
        return Ok(None);
    }
    // `readPolicy(root).slow.maxParallel`: the root's policy is always read; a root the inputs
    // hold no policy of is one this read cannot judge.
    let Some(policy) = (inputs.policy)(at) else {
        return Ok(None);
    };
    let permits = policy.slow_max_parallel();
    let Some(held) = inputs.probes.slow_slot_permits(permits) else {
        return Ok(None);
    };
    // Holders by `pid\0worktreeId`, a record without one by its kind, in first-seen order.
    let mut groups: Vec<(String, Value, i64)> = Vec::new();
    for permit in held {
        let record = permit.record;
        let id = if record["kind"] == "holder" {
            format!(
                "{}\0{}",
                number_text(&record["pid"]),
                text(&record["worktreeId"])
            )
        } else {
            format!("\0{}", text(&record["kind"]))
        };
        match groups.iter_mut().find(|(g, _, _)| *g == id) {
            None => groups.push((id, record, 1)),
            Some((_, kept, n)) => {
                *n += 1;
                // The earliest take is when the holder's hold began.
                if record["kind"] == "holder"
                    && kept["kind"] == "holder"
                    && time(&record["since"]) < time(&kept["since"])
                {
                    *kept = record;
                }
            }
        }
    }
    let mut holders = Vec::new();
    for (_, record, n) in &groups {
        holders.push(holder_of(s, inputs, record, *n)?);
    }
    // `longestFirst`: by `since`, a record without a holder last; stable.
    let since = |h: &Value| match h["kind"].as_str() {
        Some("live" | "stale") => time(&h["since"]).unwrap_or(f64::NAN),
        _ => f64::INFINITY,
    };
    holders.sort_by(|a, b| {
        (since(a) - since(b))
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(Some(squeal_json::object! {
        "permits" => permits,
        "holders" => holders,
    }))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").to_owned()
}

/// A pid as `${record.pid}` writes it.
fn number_text(value: &Value) -> String {
    squeal_json::to_string(value)
}

/// `holderOf`.
fn holder_of(
    s: &Snapshot<'_>,
    inputs: &Inputs<'_>,
    record: &Value,
    permits: i64,
) -> Result<Value, StoreError> {
    if record["kind"] != "holder" {
        return Ok(squeal_json::object! { "kind" => record["kind"].clone(), "permits" => permits });
    }
    let pid = crate::model::number(&record["pid"]).unwrap_or(-1);
    let live = inputs.probes.pid_runs(pid);
    let holder = text(&record["worktreeId"]);
    let own = holder == inputs.worktree_id;
    let peer;
    let row = if own {
        inputs.worktree
    } else {
        peer = worktree(s, &holder)?;
        peer.as_ref()
    };
    let mut o = Object::new();
    o.insert("kind", if live { "live" } else { "stale" });
    o.insert("permits", permits);
    o.insert("pid", record["pid"].clone());
    o.insert("worktreeId", record["worktreeId"].clone());
    o.insert("root", row.map(|w| w.root.as_str()));
    if own {
        o.insert("self", true);
    }
    o.insert("since", record["since"].clone());
    let held = time(&record["since"]).map_or(f64::NAN, |since| inputs.now as f64 - since);
    o.insert("heldMs", ms(held.max(0.0)));
    if live
        && !own
        && let Some(row) = row
    {
        slow_work(s, inputs, row, &mut o)?;
    }
    Ok(Value::Object(o))
}

fn ms(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9e15 {
        Value::Int(x as i64)
    } else {
        Value::Real(x)
    }
}

/// `slowWork`: what the store knows of a holder worktree's slow tier, its running files and
/// pending count, under the holder's own policy.
fn slow_work(
    s: &Snapshot<'_>,
    inputs: &Inputs<'_>,
    row: &WorktreeRecord,
    o: &mut Object,
) -> Result<(), StoreError> {
    let holder = &row.id;
    let Some(policy) = (inputs.policy)(&row.root).filter(|p| p.slow().is_some()) else {
        return Ok(());
    };
    let in_lane = |f: &TestFileRef| policy.is_slow(f);
    let keys: Vec<_> = key_rows(s, holder)?
        .into_iter()
        .filter(|row| policy.is_slow(&row.test_file))
        .collect();
    let states = read_worktree_states(s, holder)?;
    let lane = lane_counts(&states, &classify_slow(&states, &keys, &in_lane));
    let reads = LaneReads::new(s, holder, Some(row));
    let activity = live_activity(&reads, &keys, &in_lane, SLOW_GROUP, inputs.probes)?;
    if let Some(activity) = activity.filter(|a| a["kind"] == "running") {
        let running = match activity.get("paths") {
            Some(paths) if !paths.is_null() => paths.clone(),
            _ => Value::Array(vec![activity["path"].clone()]),
        };
        o.insert("running", running);
    }
    o.insert("pending", lane.pending);
    Ok(())
}
