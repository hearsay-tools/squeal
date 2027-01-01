//! What holds a pending file (`standingsOf`'s pending branch and `queuedReason`,
//! `src/core/status/standing.ts`): its own run, the tier of its lane, another worktree's claim,
//! the slow tier's or its group's turn, the revision's runner part; and before them the
//! worktree's hold, a stack bound to no pool, its lane's wait for quiet or the pool, its
//! promotion.

use std::collections::{HashMap, hash_map::Entry};

use squeal_json::{Object, Value};
use squeal_store::StoreError;

use crate::claims::{claimant_of, result_at};
use crate::group_lane::{group_at, is_group_lane};
use crate::js::kind;
use crate::lanes::{SLOW_GROUP, TESTS_GROUP};
use crate::model::{KeyRow, Phase, RunRecord, TestFileRef};
use crate::published::{quiet_wait, run_wait_key};
use crate::remote::read_unbound_not_run;
use crate::standing::Standings;
use crate::states::Tally;
use crate::yield_row::{YieldReads, overrun_of, with_yield_facts};

impl<'a> Standings<'a, '_, '_> {
    /// A pending file's standing: what holds it.
    pub(crate) fn pending(
        &self,
        file: &TestFileRef,
        id: &str,
        row: Option<&KeyRow>,
        own: &Tally,
        key: Option<&str>,
    ) -> Result<Object, StoreError> {
        let running = row.is_some_and(|r| r.pending == Some(Phase::Running)) || own.running;
        let lane = self.lane_of(file);
        let run = running.then(|| self.run_of(file)).flatten();
        // Row 019-16: every group lane's runs have their own instance and global setup.
        let setup = is_group_lane(&lane)
            .then(|| self.setups.get(&file.project))
            .flatten();
        let base = if running {
            let mut o = Object::new();
            o.insert("kind", "running");
            o.insert("lane", lane.as_str());
            o.insert("since", run.map(|r| r.started_at));
            if let Some(run) = run {
                o.insert("files", run.test_files.len() as i64);
            }
            if let Some(setup) = setup {
                o.insert("setup", squeal_json::object! { "file" => setup.as_str() });
            }
            o
        } else if let Some(unlisted) = &self.unlisted {
            unlisted.clone()
        } else {
            self.queued_reason(file, key, &lane)?
        };
        let told = self.yield_facts(base, &lane, run);
        let promoted = self.promoted.contains_key(id);
        let as_retry = kind(&told) == "queued" && !promoted && self.retried.at(file, key);
        let mut pending = told;
        if kind(&pending) == "running" {
            if let Some(Some(place)) = self.promoted.get(id) {
                pending.insert("batch", place.clone());
            }
            if let Some(overrun) = overrun_of(file, &pending, run, &self.row, self.r.now) {
                pending.insert("overrun", overrun);
            }
            let run_pool = run.and_then(|run| self.pool.as_ref()?.get(&run_wait_key(&run.id)));
            if let Some(pool) = run_pool {
                pending.insert("pool", pool.clone());
            }
        } else if as_retry {
            pending.insert("retried", true);
        }
        self.held(pending, id, &lane)
    }

    /// What holds a pending file before its own reason: the worktree's hold, a stack bound to no
    /// pool, its lane's wait for quiet or for the pool, its promotion, the slow slot.
    fn held(&self, mut pending: Object, id: &str, lane: &str) -> Result<Object, StoreError> {
        let queued = kind(&pending) == "queued";
        if let Some(hold) = self.r.holds.first()
            && (queued || kind(&pending) == "slow")
        {
            let mut o = Object::new();
            o.insert("kind", "on-hold");
            o.insert("hold", hold.clone());
            return Ok(o);
        }
        if queued && let Some(reason) = self.unbound()? {
            let mut o = Object::new();
            o.insert("kind", "remote-unbound");
            o.insert("reason", reason);
            return Ok(o);
        }
        let promoted = self.promoted.contains_key(id);
        let behind_none = pending.get("behind").is_some_and(Value::is_null);
        let own_lane = pending
            .get("lane")
            .and_then(Value::as_str)
            .map(str::to_owned);
        // What runs there comes first, as an open run does in stable: an edited file waits for
        // that, not for the quiet of the lane's catch-up.
        let running = (queued && behind_none)
            .then(|| self.running_now(lane))
            .flatten();
        if queued && behind_none && !promoted {
            let quiet = self.quiet.as_ref().filter(|_| running.is_none());
            let wait = own_lane.as_deref().and_then(|l| quiet_wait(quiet, l));
            if let Some(wait) = wait {
                for (key, value) in wait.iter() {
                    pending.insert(key.clone(), value.clone());
                }
                return Ok(pending);
            }
            let pool = self.pool.as_ref();
            let refused = own_lane.as_deref().and_then(|l| pool?.get(l));
            if let Some(refused) = refused {
                pending.insert("pool", refused.clone());
                return Ok(pending);
            }
        }
        if let Some(running) = running {
            pending.insert("runningNow", running);
        }
        if queued && promoted {
            // Row 011-51: whether the tier it is queued behind yields to it, as published.
            let tier = if behind_none {
                None
            } else {
                self.yield_in(lane)
            };
            pending.insert("promoted", true);
            if let Some(tier) = tier {
                pending.insert("yields", tier.clone());
            }
            if let Some(Some(place)) = self.promoted.get(id) {
                pending.insert("batch", place.clone());
            }
            return Ok(pending);
        }
        if kind(&pending) == "slow"
            && pending.get("group").is_none()
            && let Some(slot) = self.r.slow_slot
        {
            pending.insert("slot", slot.clone());
            return Ok(pending);
        }
        if kind(&pending) == "unlisted"
            && promoted
            && let Some(tier) = self.yield_in(lane)
            && tier.get("kind").and_then(Value::as_str) == Some("yields")
        {
            pending.insert("yields", tier.clone());
        }
        Ok(pending)
    }

    /// A file that the daemon marks as running in `lane`, and how many others. A native daemon
    /// stores a run when it has ended, so no open run names what goes on now (032-1412). Stable's
    /// stores it as it begins: without one, such a mark is left over, as it is without a daemon.
    fn running_now(&self, lane: &str) -> Option<Value> {
        if !self.r.native() {
            return None;
        }
        let lanes = self.running.get_or_init(|| {
            let mut lanes = HashMap::<String, (String, i64)>::new();
            let running = |row: &&KeyRow| row.pending == Some(Phase::Running);
            for row in self.r.keys.iter().filter(running) {
                let path = &row.test_file.path;
                match lanes.entry(self.lane_of(&row.test_file)) {
                    Entry::Vacant(e) => drop(e.insert((path.clone(), 0))),
                    Entry::Occupied(mut e) => {
                        let (first, others) = e.get_mut();
                        *others += 1;
                        if path < first {
                            first.clone_from(path);
                        }
                    }
                }
            }
            lanes
        });
        let (path, others) = lanes.get(lane)?;
        Some(squeal_json::object! { "path" => path.as_str(), "others" => *others })
    }

    /// `unboundOf()`: `unboundNotRun(readRemoteSummary(store, worktreeId))`, read once.
    fn unbound(&self) -> Result<Option<String>, StoreError> {
        if let Some(unbound) = self.unbound.get() {
            return Ok(unbound.clone());
        }
        let unbound = read_unbound_not_run(self.s, self.r.wt)?;
        Ok(self.unbound.get_or_init(|| unbound).clone())
    }

    /// `yieldFacts`: a running file's own run; a queued or unlisted file's, the open run of its lane.
    fn yield_facts(&self, pending: Object, lane: &str, run: Option<&RunRecord>) -> Object {
        let lane_of = |f: &TestFileRef| self.lane_of(f);
        let reads = YieldReads {
            row: &self.row,
            started_at: self.r.started_at,
            lane_of: &lane_of,
        };
        match kind(&pending) {
            "running" => with_yield_facts(pending, lane, run, &reads),
            "queued" | "unlisted" => with_yield_facts(pending, lane, self.run_in(lane), &reads),
            _ => pending,
        }
    }

    /// `runIn(runs, lane, policy)`: the open run of `lane`, a tier holding one file of it.
    pub(crate) fn run_in(&self, lane: &str) -> Option<&'a RunRecord> {
        self.r
            .runs
            .iter()
            .find(|run| run.test_files.iter().any(|f| self.lane_of(f) == lane))
    }

    /// `yieldIn`: whether the open run of `lane` yields, as the row holds it.
    fn yield_in(&self, lane: &str) -> Option<&Object> {
        self.run_in(lane)
            .and_then(|run| self.row.tiers.get(&run.id))
    }

    /// `runOf(runs, ref)`.
    fn run_of(&self, file: &TestFileRef) -> Option<&'a RunRecord> {
        let id = file.id();
        self.r
            .runs
            .iter()
            .find(|run| run.test_files.iter().any(|f| f.id() == id))
    }

    /// `queuedReason`: why a file not running is still queued, past the runner part.
    fn queued_reason(
        &self,
        file: &TestFileRef,
        key: Option<&str>,
        lane: &str,
    ) -> Result<Object, StoreError> {
        let mut o = Object::new();
        if let Some(key)=key
            && let Some(id)=self.r.queue.claimant(key,self.r.revision)
            && let Some(root)=crate::reads::query(self.s,
                "SELECT w.root FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id
                WHERE k.worktree_id=? AND k.project=? AND k.path=? AND k.key=? AND k.pending='running'",
                (id,&file.project,&file.path,key),|c|c.text("root"))?.pop()
        {
            return Ok(self.claim(root));
        }
        if let Some(key) = key
            && let Some(root) = claimant_of(self.s, self.r.wt, file, key, self.r.now)?
            && !result_at(self.s, key)?
        {
            return Ok(self.claim(root));
        }
        if let Some(tier) = self.run_in(lane) {
            o.insert("kind", "queued");
            o.insert("lane", lane);
            o.insert("behind", tier.started_at);
            o.insert("files", tier.test_files.len() as i64);
            return Ok(o);
        }
        let policy = self.r.policy;
        let group = policy.group_of(file);
        if group != SLOW_GROUP && group != TESTS_GROUP {
            o.insert("kind", "slow");
            let at = group_at(policy, group);
            o.insert(
                "group",
                squeal_json::object! { "name" => group, "at" => at },
            );
            return Ok(o);
        }
        if group != TESTS_GROUP {
            o.insert("kind", "slow");
            if policy.slow_trigger() == "idle" {
                o.insert("pausesOnly", true);
            }
            return Ok(o);
        }
        o.insert("kind", "queued");
        o.insert("lane", lane);
        o.insert("behind", Value::Null);
        Ok(o)
    }
}
