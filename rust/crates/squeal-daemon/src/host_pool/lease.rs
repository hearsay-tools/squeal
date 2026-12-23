//! A tier's grant: look, take, keep, publish, then stage, claim, shrink and
//! release the exact permits it took.

use squeal_json::JsString;
use squeal_presence::host::pool::{Owner, PoolDir, read_marks, write_mark};
use squeal_scheduler::capacity::host::{Ask, Kind, Refusal};

use super::{Failed, Held, HostPools, Incarnation, Lease, apply, marks};

/// What `acquire` did.
#[derive(Debug)]
pub enum Acquired {
    /// Permits are held and the mark states them. Unclaimed until
    /// [`HostPools::claim`].
    Staged {
        lease: Lease,
        grant: usize,
        floored: bool,
        log: Option<String>,
    },
    /// Nothing granted now: the policy's share or gate is short, or the
    /// permits are held elsewhere. The mark states the wait.
    Busy {
        /// For a backlog ask; a checkpoint's refusal is not classified.
        refusal: Option<Refusal>,
        log: Option<String>,
    },
    /// Nothing is held; see [`Failed`].
    Failed(Failed),
}

/// What `claim` did. Bookkeeping only: the clone's in-memory claim against
/// stage expiry is not here.
#[derive(Debug, PartialEq, Eq)]
pub enum Claim {
    Claimed,
    /// The lease answers another incarnation, generation or ask; it stays
    /// staged for its caller to unstage.
    Stale,
    Gone,
}

/// What `unstage` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Unstage {
    Released,
    /// A claimed lease never expires: nothing was released.
    Claimed,
    Gone,
}

impl HostPools {
    /// One look for `ask`, demand `generation` of `inc`: reads the fresh
    /// foreign marks excluding every root this clone serves in that
    /// directory, adds the siblings' in-memory marks, takes the plan's seek
    /// and reserve lowest index first, keeps what the policy allows, closes
    /// the excess at once and publishes the mark. A failed publication
    /// closes the kept permits and restores the policy's wait.
    pub fn acquire(&mut self, inc: Incarnation, generation: u64, ask: Ask) -> Acquired {
        let Some(key) = self.incarnations.get(&inc).cloned() else {
            return Acquired::Failed(Failed::Retired);
        };
        let now = (self.wall)();
        let Some(group) = self.groups.get_mut(&key.0) else {
            return Acquired::Failed(Failed::Retired);
        };
        let own: Vec<JsString> = group
            .roots
            .keys()
            .map(|k| JsString::from(k.as_str()))
            .collect();
        let siblings: Vec<_> = (group.roots.iter())
            .filter(|(id, _)| **id != key.1)
            .filter_map(|(_, r)| super::fresh_sibling(r, now))
            .collect();
        let Some(root) = group.roots.get_mut(&key.1) else {
            return Acquired::Failed(Failed::Retired);
        };
        let dir = match PoolDir::prepare(&root.spelled, self.uid) {
            Ok(dir) if dir.path() == key.0 => dir,
            Ok(dir) => {
                return Acquired::Failed(Failed::Moved {
                    registered: key.0.clone(),
                    now: dir.path().to_path_buf(),
                });
            }
            Err(e) => return Acquired::Failed(Failed::Dir(e)),
        };
        self.io.mark_reads += 1;
        let own_refs: Vec<&JsString> = own.iter().collect();
        let foreign = match read_marks(dir.path(), &own_refs, now as f64) {
            Ok(marks) => marks,
            Err(e) => return Acquired::Failed(Failed::Marks(e)),
        };
        let others = marks::others(&foreign, &siblings);
        let Some(plan) = root.pool.look(ask, &others, now) else {
            return Acquired::Failed(Failed::Retired);
        };
        let mut taken = Vec::new();
        if plan.seek > 0 {
            let owner = Owner {
                pid: self.pid,
                worktree_id: key.1.clone(),
            };
            let slots = root.pool.config().host_slots;
            let count = plan.seek.saturating_add(plan.reserve);
            self.io.takes += 1;
            // The plan is dropped unsettled on a failed take, as 359 allows.
            match dir.take_up_to(slots, count, &owner, &*self.wall) {
                Ok(held) => taken = held,
                Err(e) => return Acquired::Failed(Failed::Permits(e)),
            }
        }
        let keep = plan.keep(taken.len());
        let floored = plan.floored;
        // The excess, reserved for older waiters or below the fewest, goes back now.
        drop(taken.split_off(keep));
        self.io.mark_writes += 1;
        let settled = root
            .pool
            .settle(plan, keep, |m| write_mark(dir.path(), &marks::to_file(m)));
        let settled = match settled {
            Ok(s) => {
                root.written = Some(now);
                s
            }
            Err(e) => {
                self.io.failed_writes += 1;
                drop(taken);
                return Acquired::Failed(Failed::Publish(e));
            }
        };
        let Some(id) = settled.lease else {
            root.waiting.insert(inc, generation);
            let refusal = (ask.kind == Kind::Backlog)
                .then(|| root.pool.refusal())
                .flatten();
            return Acquired::Busy {
                refusal,
                log: settled.log,
            };
        };
        if root.waiting.get(&inc) == Some(&generation) {
            root.waiting.remove(&inc);
        }
        let lease = Lease(self.serial());
        self.leases.insert(
            lease,
            Held {
                inc,
                key,
                id,
                permits: taken,
                generation,
                ask,
                claimed: false,
            },
        );
        Acquired::Staged {
            lease,
            grant: settled.grant,
            floored,
            log: settled.log,
        }
    }

    /// Records that `inc`'s demand `generation` for `ask` took the staged
    /// lease. Idempotent.
    pub fn claim(&mut self, lease: Lease, inc: Incarnation, generation: u64, ask: Ask) -> Claim {
        let Some(held) = self.leases.get_mut(&lease) else {
            return Claim::Gone;
        };
        if held.inc != inc || held.generation != generation || held.ask != ask {
            return Claim::Stale;
        }
        held.claimed = true;
        Claim::Claimed
    }

    /// Releases a staged lease nobody claimed; a claimed one stays held.
    pub fn unstage(&mut self, lease: Lease) -> Unstage {
        match self.leases.get(&lease) {
            None => Unstage::Gone,
            Some(held) if held.claimed => Unstage::Claimed,
            Some(_) => {
                self.release(lease);
                Unstage::Released
            }
        }
    }

    /// Closes the lease's permits, then restates the mark. `false` when
    /// already released or retired.
    pub fn release(&mut self, lease: Lease) -> bool {
        let Some(held) = self.leases.remove(&lease) else {
            return false;
        };
        drop(held.permits);
        let now = (self.wall)();
        let Some(group) = self.groups.get_mut(&held.key.0) else {
            return true;
        };
        let Some(root) = group.roots.get_mut(&held.key.1) else {
            return true;
        };
        if let Some(update) = root.pool.release(held.id, now) {
            apply(
                &mut self.io,
                group.dir.path(),
                &held.key.1,
                update,
                &mut root.written,
                now,
            );
        }
        true
    }

    /// The lease keeps at most `workers` permits (at least 1): closes its
    /// last-taken permits at once and returns how many it closed.
    pub fn shrink(&mut self, lease: Lease, workers: usize) -> usize {
        let now = (self.wall)();
        let Some(held) = self.leases.get_mut(&lease) else {
            return 0;
        };
        let key = held.key.clone();
        let id = held.id;
        let Some(group) = self.groups.get_mut(&key.0) else {
            return 0;
        };
        let Some(root) = group.roots.get_mut(&key.1) else {
            return 0;
        };
        let (returned, update) = root.pool.shrink(id, workers, now);
        let held = self.leases.get_mut(&lease).expect("held above");
        let keep = held.permits.len().saturating_sub(returned);
        drop(held.permits.split_off(keep));
        if let Some(update) = update {
            apply(
                &mut self.io,
                group.dir.path(),
                &key.1,
                update,
                &mut root.written,
                now,
            );
        }
        returned
    }

    /// The `pool.<i>.lock` indices the lease holds, in take order.
    pub fn permits(&self, lease: Lease) -> Option<Vec<usize>> {
        let held = self.leases.get(&lease)?;
        Some(held.permits.iter().map(|p| p.index()).collect())
    }

    /// Whether the lease is claimed; `None` once released.
    pub fn claimed(&self, lease: Lease) -> Option<bool> {
        self.leases.get(&lease).map(|h| h.claimed)
    }
}
