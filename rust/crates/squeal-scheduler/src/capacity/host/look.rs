//! A tier's look at the pool (TS `LockFilePool.acquire`/`offer`, 0.1.812),
//! split so the caller takes the permits and writes the mark.

use super::gate::{backlog_share_slots, served_before};
use super::pool::{Lease, LeaseId, Pool};
use super::share::fair_shares;
use super::{Ask, Demand, Kind, Lane, Mark};

/// One look's decision. The caller takes up to `seek + reserve` free permits
/// lowest index first, keeps `keep(taken)` of them, closes the rest at once,
/// then passes the kept count to `Pool::settle`. Holds no permit itself.
#[derive(Debug)]
#[must_use = "settle the plan, or drop it when the take failed"]
pub struct Plan {
    /// The grant to seek: 0 when the gate or share leaves fewer than `fewest`.
    pub seek: usize,
    /// Permits left free for older waiters' unmet shares.
    pub reserve: usize,
    /// The fewest workers the tier runs: below it nothing is kept.
    pub fewest: usize,
    /// The floor admitted the tier (021 D18).
    pub floored: bool,
    /// The tier's share after the project's cap, before the CPU gate.
    pub target: usize,
    pub(super) wanted: usize,
    lane: Lane,
    kind: Kind,
    pub(super) gated: usize,
    entitled: usize,
    in_use: usize,
    demand: usize,
    pub(super) now: i64,
    turn: u64,
}

impl Plan {
    /// Of `taken` permits held after asking for `seek + reserve`, how many to
    /// keep: what is left after the reserve, at most `seek`, and none when
    /// fewer than `fewest`. The single owner of the reserve subtraction.
    pub fn keep(&self, taken: usize) -> usize {
        if self.seek == 0 {
            return 0;
        }
        let keep = self.seek.min(taken.saturating_sub(self.reserve));
        if keep < self.fewest { 0 } else { keep }
    }
}

/// A settled look: the lease when it got permits, and what to log.
#[derive(Debug, PartialEq)]
pub struct Settled {
    pub lease: Option<LeaseId>,
    pub grant: usize,
    /// The written mark.
    pub mark: Mark,
    /// The ceiling's episode line, when `Config::log`.
    pub log: Option<String>,
}

struct Share {
    others: Vec<Mark>,
    in_use: usize,
    demand: usize,
    shares: std::collections::BTreeMap<String, usize>,
    entitled: usize,
    target: usize,
}

impl Pool {
    /// A tier's look over the fresh foreign `marks` at wall-clock `now`.
    /// `None` once closed. The pool may read the CPU sources.
    pub fn look(&mut self, ask: Ask, marks: &[Mark], now: i64) -> Option<Plan> {
        if self.closed {
            return None;
        }
        self.forget(now);
        self.idle_since = None;
        self.end_quiet();
        let wanted = ask.want.max(1);
        let fewest = wanted.min(self.most()).min(ask.least.max(1));
        let s = self.share(wanted, ask.lane, ask.kind, fewest, marks);
        let rank = self.since.unwrap_or(now);
        let reserve = s
            .others
            .iter()
            .filter(|o| served_before(o, ask.lane, rank))
            .map(|o| {
                s.shares
                    .get(&o.id)
                    .copied()
                    .unwrap_or(0)
                    .saturating_sub(o.grant)
            })
            .sum();
        let gated = self.gated(&s.others, s.in_use, s.target, ask, rank, fewest, now);
        let allowed = s.target.min(gated);
        let turn = self.bump();
        Some(Plan {
            seek: if allowed < fewest { 0 } else { allowed },
            reserve,
            fewest,
            floored: self.floored,
            target: s.target,
            wanted,
            lane: ask.lane,
            kind: ask.kind,
            gated,
            entitled: s.entitled,
            in_use: s.in_use,
            demand: s.demand,
            now,
            turn,
        })
    }

    /// The grant a look would give now, taking nothing (011 C4 step 5).
    pub fn offer(
        &mut self,
        want: usize,
        lane: Lane,
        kind: Kind,
        marks: &[Mark],
        now: i64,
    ) -> usize {
        if self.closed {
            return 0;
        }
        let ask = Ask {
            want: want.max(1),
            lane,
            least: 1,
            kind,
        };
        let s = self.share(ask.want, lane, kind, 1, marks);
        let rank = self.since.unwrap_or(now);
        s.target
            .min(self.gated(&s.others, s.in_use, s.target, ask, rank, 1, now))
    }

    /// Records the look's outcome with `kept` permits and writes the mark
    /// through `write`. When `write` fails, the waiter state and the lease
    /// are restored and the caller closes the kept permits. Panics on a plan
    /// older than the last look.
    pub fn settle<E>(
        &mut self,
        plan: Plan,
        kept: usize,
        write: impl FnOnce(&Mark) -> Result<(), E>,
    ) -> Result<Settled, E> {
        assert_eq!(plan.turn, self.peek(), "a stale plan was settled");
        let grant = if kept < plan.fewest { 0 } else { kept };
        let now = plan.now;
        let log = (plan.kind == Kind::Backlog)
            .then(|| self.log_refusal(&plan, grant))
            .flatten();
        let saved = (
            self.since,
            self.slow_waiting,
            self.least,
            self.pending,
            self.mark.clone(),
        );
        self.since = if self.served(grant, plan.entitled, plan.in_use) {
            None
        } else {
            Some(saved.0.unwrap_or(now))
        };
        self.slow_waiting =
            self.since.is_some() && plan.lane == Lane::Slow && (saved.0.is_none() || saved.1);
        self.least = if self.since.is_none() { 1 } else { plan.fewest };
        self.pending = if grant == 0 { plan.wanted } else { 0 };
        let lease = (grant > 0).then(|| LeaseId(self.bump()));
        if let Some(id) = lease {
            let held = Lease {
                grant,
                want: plan.wanted,
                kind: plan.kind,
            };
            self.leases.insert(id, held);
        }
        let super::Update::Write(mark) = self.publish(plan.demand, plan.in_use + grant) else {
            unreachable!("publish writes");
        };
        if let Err(e) = write(&mark) {
            if let Some(id) = lease {
                self.leases.remove(&id);
            }
            (
                self.since,
                self.slow_waiting,
                self.least,
                self.pending,
                self.mark,
            ) = saved;
            return Err(e);
        }
        if grant == 0 {
            if self.leases.is_empty() {
                self.idle_since = Some(now);
            }
        } else {
            self.activate(now);
        }
        Ok(Settled {
            lease,
            grant,
            mark,
            log,
        })
    }

    fn share(&self, wanted: usize, lane: Lane, kind: Kind, least: usize, marks: &[Mark]) -> Share {
        let others: Vec<Mark> = marks
            .iter()
            .filter(|m| m.id != self.config.id)
            .cloned()
            .collect();
        let in_use = self.in_use();
        let demand = self.demand() + wanted;
        let me = Demand {
            id: self.config.id.clone(),
            want: demand,
            since: self.since,
            slow: lane == Lane::Slow,
            least,
            project: self.config.project.clone(),
        };
        let mut demands = vec![me];
        demands.extend(others.iter().filter(|o| o.want > 0).map(Mark::demand));
        let total = match kind {
            Kind::Checkpoint => self.config.host_slots,
            Kind::Backlog => {
                let least = demands.iter().map(|d| d.least).max().unwrap_or(1);
                backlog_share_slots(self.ceiling, self.config.host_slots, least)
            }
        };
        let shares = fair_shares(total, &demands);
        let mine = shares.get(&self.config.id).copied().unwrap_or(0);
        let entitled = wanted.min(mine.saturating_sub(in_use));
        let mut target = entitled;
        if let Some(project) = &self.config.project {
            let held: usize = others
                .iter()
                .filter(|o| o.project.as_ref().is_some_and(|p| p.id == project.id))
                .map(|o| o.grant)
                .sum();
            target = target.min(project.slots.saturating_sub(held + in_use));
        }
        Share {
            others,
            in_use,
            demand,
            shares,
            entitled,
            target,
        }
    }
}
