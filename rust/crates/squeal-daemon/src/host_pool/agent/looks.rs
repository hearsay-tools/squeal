//! A round's second half: one driver look per due demand, answered on the
//! bridge with the monotonic time read after the look's I/O.

use std::collections::BTreeSet;
use std::path::PathBuf;

use squeal_presence::host::pool::PoolError;
use squeal_scheduler::capacity::{Answer, Reply, Root};

use super::super::{Acquired, Failed};
use super::{Agent, RECHECK_MS, Reg, Standing, Token, Wait};

/// A look that must stay pending: the directory's identity or safety is in
/// question, or the driver no longer knows the incarnation. Not pool I/O,
/// so never `Answer::Failed` (no ungranted access) and never `Busy`.
fn closed(f: &Failed) -> bool {
    matches!(
        f,
        Failed::Moved { .. }
            | Failed::Retired
            | Failed::Mismatch { .. }
            | Failed::Dir(PoolError::Refused(_))
            | Failed::Permits(PoolError::Refused(_))
    )
}

impl Agent {
    /// New demands first (older roots first), then pending and refused
    /// demands that are due or whose directory had capacity given back.
    /// Each demand looks at most once per round.
    pub(super) fn look_all(&mut self, grew: &BTreeSet<PathBuf>) {
        self.fail_unserved();
        let now = (self.mono)();
        let mut order: Vec<(Root, u64, bool)> = Vec::new();
        for (root, served) in &self.served {
            if served.inc().is_none() {
                continue;
            }
            let fresh = served.unanswered.iter().filter(|(_, w)| w.due == 0);
            order.extend(fresh.map(|(g, _)| (*root, *g, false)));
        }
        for (root, served) in &self.served {
            let Some(inc) = served.inc() else {
                continue;
            };
            let prompted = self.pools.dir(inc).is_some_and(|d| grew.contains(d));
            let pending = (served.unanswered.iter()).filter(|(_, w)| w.due != 0 && w.due <= now);
            let refused = (served.refused.iter()).filter(|(_, w)| prompted || w.due <= now);
            order.extend(pending.chain(refused).map(|(g, _)| (*root, *g, true)));
        }
        let mut looked = BTreeSet::new();
        for (root, generation, recheck) in order {
            if looked.insert(generation) {
                self.look(root, generation, recheck);
            }
        }
    }

    /// A root the driver could not register for pool I/O runs on clone
    /// accounting: each of its demands is answered `Failed` (C10).
    fn fail_unserved(&mut self) {
        let now = (self.mono)();
        for (root, served) in &mut self.served {
            if !matches!(served.reg, Reg::Waiting { .. })
                || !matches!(served.standing, Standing::Failed(_))
            {
                continue;
            }
            for generation in std::mem::take(&mut served.unanswered).into_keys() {
                self.counts.failed += 1;
                self.exchange
                    .refused(now, *root, generation, Answer::Failed);
            }
        }
    }

    fn look(&mut self, root: Root, generation: u64, recheck: bool) {
        let Some(served) = self.served.get(&root) else {
            return;
        };
        let Some(inc) = served.inc() else {
            return;
        };
        let Some(wait) = (served.unanswered.get(&generation))
            .or(served.refused.get(&generation))
            .copied()
        else {
            return;
        };
        self.counts.looks += 1;
        self.counts.rechecks += u64::from(recheck);
        let got = self.pools.acquire(inc, generation, wait.ask);
        let after = (self.mono)();
        let dir = self.dir_of(root);
        let served = self.served.get_mut(&root).expect("served above");
        match got {
            Acquired::Staged { lease, grant, .. } => {
                self.counts.staged += 1;
                served.unanswered.remove(&generation);
                served.refused.remove(&generation);
                if served.last_busy == Some(generation) {
                    served.last_busy = None;
                }
                served.standing = Standing::Served;
                self.next_token += 1;
                let token = self.next_token;
                match (self.exchange).staged(after, root, generation, token, grant) {
                    Reply::Installed => {
                        let ask = wait.ask;
                        let claimed = false;
                        let t = Token {
                            root,
                            lease,
                            ask,
                            claimed,
                        };
                        self.tokens.insert(token, t);
                    }
                    Reply::Stale => {
                        self.counts.stale_stages += 1;
                        self.pools.release(lease);
                        self.prompted.extend(dir);
                    }
                }
                self.unwait(root);
            }
            Acquired::Busy { .. } => {
                self.counts.busy += 1;
                served.unanswered.remove(&generation);
                served.last_busy = Some(generation);
                served.standing = Standing::Served;
                match (self.exchange).refused(after, root, generation, Answer::Busy) {
                    Reply::Installed => {
                        let due = after.saturating_add(RECHECK_MS);
                        let ask = wait.ask;
                        served.refused.insert(generation, Wait { ask, due });
                    }
                    Reply::Stale => {
                        self.counts.stale_refusals += 1;
                        served.refused.remove(&generation);
                        self.unwait(root);
                        self.prompted.extend(dir);
                    }
                }
            }
            Acquired::Failed(f) if closed(&f) => {
                self.counts.closed += 1;
                served.standing = Standing::Closed(format!("{f:?}"));
                let due = after.saturating_add(RECHECK_MS);
                let held = (served.unanswered.get_mut(&generation))
                    .or(served.refused.get_mut(&generation));
                if let Some(w) = held {
                    w.due = due;
                }
            }
            Acquired::Failed(_) => {
                self.counts.failed += 1;
                served.unanswered.remove(&generation);
                served.refused.remove(&generation);
                // Nothing is held and the driver's wait is unchanged.
                (self.exchange).refused(after, root, generation, Answer::Failed);
                self.unwait(root);
            }
        }
    }
}
