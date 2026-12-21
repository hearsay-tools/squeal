//! Tiers without a lease: edits' CPU, quiet demand, withdrawal and the
//! refresh tick.

use squeal_presence::host::pool::PoolDir;

use super::{Edit, HostPools, Incarnation, apply};

impl HostPools {
    /// An edit's tier of `inc` runs `workers` wide: the mark states its CPU.
    /// `None` without a tree source (no CPU gate, no mark), as TS. The CPU is
    /// counted even when the directory check fails; only the write is skipped.
    pub fn running(&mut self, inc: Incarnation, workers: usize) -> Option<Edit> {
        let key = self.incarnations.get(&inc)?.clone();
        let now = (self.wall)();
        let uid = self.uid;
        let group = self.groups.get_mut(&key.0)?;
        let root = group.roots.get_mut(&key.1)?;
        let (id, update) = root.pool.running(workers, now)?;
        if prepared(&root.spelled, uid, &key.0) {
            apply(
                &mut self.io,
                group.dir.path(),
                &key.1,
                update,
                &mut root.written,
                now,
            );
        }
        let edit = Edit(self.serial());
        self.edits.insert(edit, (inc, id));
        Some(edit)
    }

    /// The edit's tier ended. `false` when already ended.
    pub fn end(&mut self, edit: Edit) -> bool {
        let Some((inc, id)) = self.edits.remove(&edit) else {
            return false;
        };
        let now = (self.wall)();
        let Some(key) = self.incarnations.get(&inc) else {
            return true;
        };
        let Some(group) = self.groups.get_mut(&key.0) else {
            return true;
        };
        let Some(root) = group.roots.get_mut(&key.1) else {
            return true;
        };
        if let Some(update) = root.pool.end(id, now) {
            apply(
                &mut self.io,
                group.dir.path(),
                &key.1,
                update,
                &mut root.written,
                now,
            );
        }
        true
    }

    /// `inc`'s lanes wait for quiet with `files` backlog files; 0 ends it.
    /// The root's incarnations state one sum.
    pub fn expect_backlog(&mut self, inc: Incarnation, files: usize) {
        let Some(key) = self.incarnations.get(&inc).cloned() else {
            return;
        };
        let now = (self.wall)();
        let uid = self.uid;
        let Some(group) = self.groups.get_mut(&key.0) else {
            return;
        };
        let Some(root) = group.roots.get_mut(&key.1) else {
            return;
        };
        let before = root.quiet.insert(inc, files);
        if files == 0 {
            root.quiet.remove(&inc);
            if before.is_none() {
                return;
            }
        }
        let total = root
            .quiet
            .values()
            .fold(0usize, |a, b| a.saturating_add(*b));
        if let Some(update) = root.pool.expect_backlog(total, now)
            && prepared(&root.spelled, uid, &key.0)
        {
            apply(
                &mut self.io,
                group.dir.path(),
                &key.1,
                update,
                &mut root.written,
                now,
            );
        }
    }

    /// The caller explicitly cancelled `inc`'s refused demand `generation`.
    /// Only that incarnation's latest refused generation counts; an obsolete
    /// one does nothing. When no incarnation of the root still has a refused
    /// demand, the pool withdraws its wait (`Pool::withdraw`): the pending
    /// want leaves the mark now instead of after TS's 30 s forget. Returns
    /// whether the generation was outstanding.
    pub fn withdraw(&mut self, inc: Incarnation, generation: u64) -> bool {
        let Some(key) = self.incarnations.get(&inc).cloned() else {
            return false;
        };
        let now = (self.wall)();
        let Some(group) = self.groups.get_mut(&key.0) else {
            return false;
        };
        let Some(root) = group.roots.get_mut(&key.1) else {
            return false;
        };
        if root.waiting.get(&inc) != Some(&generation) {
            return false;
        }
        root.waiting.remove(&inc);
        if root.waiting.is_empty()
            && let Some(update) = root.pool.withdraw(now)
        {
            apply(
                &mut self.io,
                group.dir.path(),
                &key.1,
                update,
                &mut root.written,
                now,
            );
        }
        true
    }

    /// The refresh tick, every `MARK_REFRESH_MS` while any pool ticks:
    /// measures each ticking pool's tree and restates its mark. Returns
    /// whether any pool still ticks.
    pub fn refresh(&mut self) -> bool {
        let now = (self.wall)();
        let mut ticking = false;
        for group in self.groups.values_mut() {
            for (id, root) in &mut group.roots {
                if let Some(update) = root.pool.refresh(now) {
                    apply(
                        &mut self.io,
                        group.dir.path(),
                        id,
                        update,
                        &mut root.written,
                        now,
                    );
                }
                ticking |= root.pool.ticking();
            }
        }
        ticking
    }
}

/// The directory still prepares where it was registered (TS checks it before
/// `running` and `expectBacklog` write).
fn prepared(spelled: &std::path::Path, uid: u32, registered: &std::path::Path) -> bool {
    PoolDir::prepare(spelled, uid).is_ok_and(|d| d.path() == registered)
}
