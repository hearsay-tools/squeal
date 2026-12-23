//! One scenario step against the simulated directory, as `oracle.mjs` runs it.

use super::codec::{count, num};
use super::replay::{Dir, Sim, kind, lane};
use squeal_json::Value;
use squeal_scheduler::capacity::host::{Ask, LeaseId, Update};

pub(super) fn run_step(dir: &mut Dir, sims: &mut [Sim], p: usize, step: &Value, now: i64) -> Value {
    let id = sims[p].pool.config().id.clone();
    let file = |step: &Value| {
        step["file"].as_str().map_or_else(
            || format!("pool.mark.@{}", step["id"].as_str().unwrap()),
            str::to_owned,
        )
    };
    let sim = &mut sims[p];
    match step["do"].as_str().unwrap() {
        "readings" => {
            let mut src = sim.src.lock().unwrap();
            let list = |k: &str| {
                step[k]
                    .as_array()
                    .map(|a| a.iter().map(num).collect::<Vec<_>>())
                    .unwrap_or_default()
            };
            src.tree.extend(list("tree"));
            src.host.extend(list("host"));
        }
        "mark" => {
            let age = step["age"].as_i64().unwrap_or(0);
            dir.files.insert(
                file(step),
                (step["text"].as_str().unwrap().to_owned(), now - age),
            );
        }
        "unmark" => {
            dir.files.remove(&file(step));
        }
        "hold" => {
            assert!(
                dir.permits
                    .insert(count(&step["index"]).unwrap(), None)
                    .is_none()
            );
        }
        "free" => {
            dir.permits.remove(&count(&step["index"]).unwrap());
        }
        "acquire" => {
            let ask = Ask {
                want: count(&step["want"]).unwrap(),
                lane: lane(&step["lane"]),
                least: count(&step["least"]).unwrap_or(1),
                kind: kind(&step["kind"]),
            };
            let marks = dir.marks(&id, now);
            let plan = sim.pool.look(ask, &marks, now).unwrap();
            let mut taken = Vec::new();
            let host_slots = sim.pool.config().host_slots;
            for i in 0..host_slots {
                if taken.len() >= plan.seek + plan.reserve || plan.seek == 0 {
                    break;
                }
                if let std::collections::btree_map::Entry::Vacant(e) = dir.permits.entry(i) {
                    e.insert(Some(p));
                    taken.push(i);
                }
            }
            let kept = plan.keep(taken.len());
            for i in taken.split_off(kept) {
                dir.permits.remove(&i);
            }
            let fail = step["failWrite"].as_bool() == Some(true);
            let mut written = None;
            match sim.pool.settle(plan, kept, |m| {
                if fail {
                    Err(())
                } else {
                    written = Some(m.clone());
                    Ok(())
                }
            }) {
                Ok(settled) => {
                    dir.apply(&id, written.map(Update::Write), now);
                    sim.log.extend(settled.log);
                    if let Some(lease) = settled.lease {
                        sim.leases.push(lease);
                        sim.permits.insert(lease, taken);
                    }
                    return Value::Int(settled.grant as i64);
                }
                Err(()) => {
                    for i in taken {
                        dir.permits.remove(&i);
                    }
                    return Value::from("error");
                }
            }
        }
        "offer" => {
            let marks = dir.marks(&id, now);
            let want = count(&step["want"]).unwrap();
            return Value::Int(sim.pool.offer(
                want,
                lane(&step["lane"]),
                kind(&step["kind"]),
                &marks,
                now,
            ) as i64);
        }
        "shrink" | "release" if sim.leases.get(count(&step["lease"]).unwrap()).is_none() => {
            return Value::from("no lease");
        }
        "shrink" => {
            let lease = sim.leases[count(&step["lease"]).unwrap()];
            let (returned, update) = sim
                .pool
                .shrink(lease, count(&step["workers"]).unwrap(), now);
            free_last(dir, sim, lease, returned);
            dir.apply(&id, update, now);
        }
        "release" => {
            let lease = sim.leases[count(&step["lease"]).unwrap()];
            let update = sim.pool.release(lease, now);
            if update.is_some() {
                free_last(dir, sim, lease, usize::MAX);
            }
            dir.apply(&id, update, now);
        }
        "running" => {
            let started = sim.pool.running(count(&step["workers"]).unwrap(), now);
            sim.edits.push(started.as_ref().map(|s| s.0));
            dir.apply(&id, started.map(|s| s.1), now);
        }
        "end" => {
            if let Some(edit) = sim.edits[count(&step["edit"]).unwrap()] {
                let update = sim.pool.end(edit, now);
                dir.apply(&id, update, now);
            }
        }
        "expect" => {
            let update = sim.pool.expect_backlog(count(&step["files"]).unwrap(), now);
            dir.apply(&id, update, now);
        }
        "tick" => {
            let update = sim.pool.refresh(now);
            dir.apply(&id, update, now);
        }
        "close" => {
            let update = sim.pool.close(now);
            for (_, held) in std::mem::take(&mut sim.permits) {
                for i in held {
                    dir.permits.remove(&i);
                }
            }
            dir.apply(&id, Some(update), now);
        }
        other => panic!("unknown step {other}"),
    }
    Value::Null
}

/// Closes the last `returned` permits the lease took, as TS `splice` does.
fn free_last(dir: &mut Dir, sim: &mut Sim, lease: LeaseId, returned: usize) {
    let held = sim.permits.entry(lease).or_default();
    let keep = held.len().saturating_sub(returned);
    for i in held.split_off(keep) {
        dir.permits.remove(&i);
    }
}
