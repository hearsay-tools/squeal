//! A round's first half: everything the bridge said except new demands,
//! applied before any look so a look never counts permits already given back.

use std::collections::BTreeSet;
use std::path::PathBuf;

use squeal_scheduler::capacity::{Notice, Root};

use super::{Agent, Reg, Served, Standing, Wait};

impl Agent {
    /// Polls at `now` and applies withdrawals, releases, claims, shrinks,
    /// CPU, quiet demand and retirements, and records new demands. `grew`
    /// collects directories with capacity given back.
    pub(super) fn settle(&mut self, now: u64, grew: &mut BTreeSet<PathBuf>) {
        for notice in self.exchange.poll(now) {
            match notice {
                Notice::Demand {
                    root,
                    generation,
                    ask,
                    ..
                } => {
                    let served = self.served_mut(root);
                    // A root waiting to register looks when it registers.
                    let due = match served.reg {
                        Reg::Waiting { retry, .. } => retry,
                        _ => 0,
                    };
                    served.unanswered.insert(generation, Wait { ask, due });
                }
                Notice::Withdrawn { root, generation } => self.withdrawn(root, generation, grew),
                Notice::Release { root, token } => {
                    if let Some(t) = self.tokens.remove(&token) {
                        self.pools.release(t.lease);
                        grew.extend(self.dir_of(root));
                    }
                }
                Notice::Claimed {
                    root,
                    generation,
                    token,
                } => {
                    let inc = self.served.get(&root).and_then(Served::inc);
                    if let (Some(t), Some(inc)) = (self.tokens.get_mut(&token), inc) {
                        // Bookkeeping only: the bridge's claim already holds it.
                        self.pools.claim(t.lease, inc, generation, t.ask);
                        t.claimed = true;
                    }
                }
                Notice::Shrink {
                    root,
                    token,
                    workers,
                } => {
                    if let Some(t) = self.tokens.get(&token)
                        && self.pools.shrink(t.lease, workers.max(1)) > 0
                    {
                        grew.extend(self.dir_of(root));
                    }
                }
                Notice::Running { root, workers } => self.running(root, workers, grew),
                Notice::Quiet { root, files } => self.quiet(root, files, now, grew),
                Notice::Retired { root } => self.retired(root, now, grew),
            }
        }
    }

    pub(super) fn served_mut(&mut self, root: Root) -> &mut Served {
        self.served
            .entry(root)
            .or_insert_with(|| Served::new(Reg::Unregistered, Standing::Unregistered))
    }

    /// A demand ended without a stage. An unanswered one is dropped; a
    /// refused one leaves the driver's wait only when no other demand of the
    /// root is still refused, so a surviving purpose keeps its seniority.
    fn withdrawn(&mut self, root: Root, generation: u64, grew: &mut BTreeSet<PathBuf>) {
        let Some(served) = self.served.get_mut(&root) else {
            return;
        };
        served.unanswered.remove(&generation);
        if served.refused.remove(&generation).is_some() {
            self.unwait(root);
            // The mark states the latest look's want: the survivors restate theirs.
            grew.extend(self.dir_of(root));
        }
    }

    /// With no refused demand left, withdraws the driver's waiting generation.
    pub(super) fn unwait(&mut self, root: Root) {
        let Some(served) = self.served.get_mut(&root) else {
            return;
        };
        if !served.refused.is_empty() {
            return;
        }
        if let (Some(inc), Some(generation)) = (served.inc(), served.last_busy.take()) {
            self.pools.withdraw(inc, generation);
        }
    }

    /// The root's unleased workers, stated when it is served.
    pub(super) fn running(&mut self, root: Root, workers: usize, grew: &mut BTreeSet<PathBuf>) {
        let served = self.served_mut(root);
        let before = served.running;
        served.running = workers;
        if served.inc().is_none() || workers == before {
            return;
        }
        self.restate_running(root);
        if workers < before {
            grew.extend(self.dir_of(root));
        }
    }

    /// States the root's unleased width as one edit tier. The new width is
    /// stated before the old one ends, so the mark never dips below what runs.
    pub(super) fn restate_running(&mut self, root: Root) {
        let Some(served) = self.served.get(&root) else {
            return;
        };
        let (Some(inc), workers) = (served.inc(), served.running) else {
            return;
        };
        let new = if workers > 0 {
            self.pools.running(inc, workers)
        } else {
            None
        };
        let served = self.served.get_mut(&root).expect("served above");
        if let Some(old) = std::mem::replace(&mut served.edit, new) {
            self.pools.end(old);
        }
    }

    pub(super) fn quiet(
        &mut self,
        root: Root,
        files: usize,
        now: u64,
        grew: &mut BTreeSet<PathBuf>,
    ) {
        let served = self.served_mut(root);
        let before = served.quiet;
        served.quiet = files;
        served.quiet_at = now;
        let Some(inc) = served.inc() else {
            return;
        };
        self.counts.quiet_writes += 1;
        self.pools.expect_backlog(inc, files);
        if files < before {
            grew.extend(self.dir_of(root));
        }
    }

    /// The incarnation ended: its driver incarnation retires (its leases
    /// close, its edits end, its quiet and waiting demand go). A root
    /// waiting on a conflict may now register.
    fn retired(&mut self, root: Root, now: u64, grew: &mut BTreeSet<PathBuf>) {
        let dir = self.dir_of(root);
        let Some(served) = self.served.remove(&root) else {
            return;
        };
        let left: Vec<u64> = (self.tokens.iter())
            .filter(|(_, t)| t.root == root)
            .map(|(k, _)| *k)
            .collect();
        for token in left {
            let t = self.tokens.remove(&token).expect("listed above");
            self.pools.release(t.lease);
        }
        if let Some(inc) = served.inc() {
            // The last incarnation's pool drops its readers: weigh it first,
            // so its share stops counting now and the survivors are not
            // charged its part.
            self.reweigh();
            self.pools.retire(inc);
        }
        grew.extend(dir);
        for other in self.served.values_mut() {
            if let Reg::Waiting { retry, .. } = &mut other.reg {
                *retry = (*retry).min(now);
            }
        }
    }
}
