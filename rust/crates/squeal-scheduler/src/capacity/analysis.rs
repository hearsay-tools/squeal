//! One synchronous analysis part, beside the registration's engine. Never
//! reserve a registration or carry a lock across provider or writer calls.
use super::bridge::{ANALYSIS, Cap};
use super::{Admission, Capacity, host};

/// TS lint's look: `take(1, "slow", 1, "backlog")` (`lint/pass/parts.ts`).
const LINT: host::Ask = host::Ask {
    want: 1,
    lane: host::Lane::Slow,
    least: 1,
    kind: host::Kind::Backlog,
};

#[must_use = "keep the charge until the part ends"]
pub struct AnalysisPermit {
    pool: Capacity,
    edit: bool,
    /// (owner, token) of a host lease; no token: an edit's, or a part that
    /// started without the pool.
    host: Option<(u64, Option<u64>)>,
}

/// One registration's analysis, independent of its engine turns: a
/// separate handle, so lint and engine never share the `Admission`.
#[derive(Clone)]
pub struct Analysis {
    pool: Capacity,
    owner: u64,
}

impl Admission {
    pub fn analysis(&self) -> Analysis {
        Analysis {
            pool: self.pool.clone(),
            owner: self.owner,
        }
    }
}

impl Capacity {
    /// Try one local worker, respecting engine reservations and live waiters.
    /// `now` uses the clone's turn clock. On refusal return the pool limit for
    /// status. The caller schedules its retry, without leaving a waiter behind.
    /// A host-enabled pool refuses: its analysis asks through `Analysis`.
    pub fn try_backlog(&self, now: u64) -> Result<AnalysisPermit, usize> {
        let mut state = self.state.lock().unwrap();
        state.waiting.retain(|w| w.expires > now);
        if state.bridge.is_some() || !state.waiting.is_empty() || state.free(self.limit) == 0 {
            return Err(self.limit);
        }
        state.analysis.local += 1;
        Ok(AnalysisPermit {
            pool: self.clone(),
            edit: false,
            host: None,
        })
    }

    /// Edits may exceed the pool limit, but reduce future offers immediately.
    pub fn running_edit(&self) -> AnalysisPermit {
        self.state.lock().unwrap().analysis.unleased += 1;
        AnalysisPermit {
            pool: self.clone(),
            edit: true,
            host: None,
        }
    }
}

/// Why a lint ask got no permit (032-381).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalysisWait {
    /// Clone accounting refused (full, or queued engine waiters), or the
    /// pool has no host. No demand recorded: the caller's 2 s recheck.
    Clone,
    /// The host has not answered this live lint demand yet. Not a refusal:
    /// offer again within 250 ms, keeping its generation.
    Pending,
    /// The host refused it (TS's ungranted wait). Offer again within 250 ms
    /// to keep the place.
    Busy,
    /// `offer` only: `try_lint` may take a permit now (a stage for the live
    /// demand, or clone accounting after an explicit host failure). Nothing
    /// was claimed.
    Ready,
}

impl Analysis {
    /// As `Capacity::try_backlog`, also needing a host permit staged for
    /// this root. Each try renews the lint demand for 250 ms; never waits.
    pub fn try_backlog(&self, now: u64) -> Result<AnalysisPermit, usize> {
        self.try_lint(now).map_err(|(limit, _)| limit)
    }

    /// `try_backlog` saying why it refused, with the pool limit for status.
    pub fn try_lint(&self, now: u64) -> Result<AnalysisPermit, (usize, AnalysisWait)> {
        self.ask(now, true)
            .map(|permit| permit.expect("a claiming ask returns its permit"))
    }

    /// The same look and renewal as `try_lint`, but never claims: a staged
    /// permit stays staged (and lapses with its demand) until `try_lint`.
    pub fn offer(&self, now: u64) -> AnalysisWait {
        match self.ask(now, false) {
            Ok(_) => AnalysisWait::Ready,
            Err((_, wait)) => wait,
        }
    }

    /// Drops this root's lint demand and releases its unclaimed stage, if
    /// any. Claimed permits stay held until they drop.
    pub fn withdraw(&self) {
        let mut state = self.pool.state.lock().unwrap();
        let Some(b) = &mut state.bridge else {
            return;
        };
        b.withdraw(self.owner, ANALYSIS);
        drop(state);
        self.pool.signal.notify_all();
    }

    fn ask(&self, now: u64, claim: bool) -> Result<Option<AnalysisPermit>, (usize, AnalysisWait)> {
        let limit = self.pool.limit;
        let mut state = self.pool.state.lock().unwrap();
        let clock = state.host_clock(now);
        state.waiting.retain(|w| w.expires > now);
        if !state.waiting.is_empty() || state.free(limit) == 0 {
            return Err((limit, AnalysisWait::Clone));
        }
        let cap = (state.bridge.as_ref())
            .map_or(Cap::Clone, |b| b.look(self.owner, ANALYSIS, LINT, clock));
        let budget = (state.bridge.as_ref()).and_then(|b| b.limits(self.owner)?.budget.into());
        let token = match cap {
            Cap::Clone if budget.is_some_and(|b| state.alone(b, 1) == 0) => {
                return Err((limit, AnalysisWait::Clone));
            }
            Cap::Clone => None, // Stated as running below, as an edit is.
            Cap::Staged { token, .. } => Some(token),
            Cap::Pending | Cap::Refused => {
                if let Some(b) = &mut state.bridge {
                    b.want(self.owner, ANALYSIS, LINT, clock);
                }
                drop(state);
                self.pool.signal.notify_all();
                let wait = match cap {
                    Cap::Refused => AnalysisWait::Busy,
                    _ => AnalysisWait::Pending,
                };
                return Err((limit, wait));
            }
        };
        if !claim {
            if token.is_some()
                && let Some(b) = &mut state.bridge
            {
                b.want(self.owner, ANALYSIS, LINT, clock);
            }
            return Ok(None);
        }
        if let Some(b) = &mut state.bridge {
            match token {
                Some(token) => b.hold(self.owner, token, 1),
                None => b.analysis(self.owner, true),
            }
        }
        state.analysis.local += 1;
        drop(state);
        self.pool.signal.notify_all();
        Ok(Some(AnalysisPermit {
            pool: self.pool.clone(),
            edit: false,
            host: Some((self.owner, token)),
        }))
    }

    /// As `Capacity::running_edit`, stating its CPU on this root's mark.
    pub fn running_edit(&self) -> AnalysisPermit {
        let mut state = self.pool.state.lock().unwrap();
        state.analysis.unleased += 1;
        if let Some(b) = &mut state.bridge {
            b.analysis(self.owner, true);
        }
        drop(state);
        self.pool.signal.notify_all();
        AnalysisPermit {
            pool: self.pool.clone(),
            edit: true,
            host: Some((self.owner, None)),
        }
    }

    /// Whether the host pool failed for this registration's last answer.
    pub fn host_failed(&self) -> bool {
        let state = self.pool.state.lock().unwrap();
        state.bridge.as_ref().is_some_and(|b| b.failed(self.owner))
    }
}

impl Drop for AnalysisPermit {
    fn drop(&mut self) {
        let mut state = self.pool.state.lock().unwrap();
        if self.edit {
            state.analysis.unleased -= 1;
        } else {
            state.analysis.local -= 1;
        }
        if let (Some(b), Some((owner, token))) = (&mut state.bridge, self.host) {
            match token {
                Some(token) => b.release(owner, token),
                None => b.analysis(owner, false),
            }
        }
        drop(state);
        self.pool.signal.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ask, Kind, Lane, capacity::Usage};

    fn one() -> Capacity {
        Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap())
    }

    #[test]
    fn analysis_and_engine_share_load_not_registrations() {
        let pool = one();
        let lease = pool.try_backlog(0).unwrap();
        assert!(pool.try_backlog(0).is_err());
        let mut engine = pool.register().unwrap();
        let ask = Ask {
            lane: Lane(0),
            kind: Kind::Backlog,
            want: 1,
            least: 1,
            pool: crate::PoolAsk::of(Kind::Backlog),
        };
        let mut turn = engine.turn(0);
        assert!(turn.offer(ask).is_none());
        assert!(turn.finish(None).retry_at.is_some());
        let edit = pool.running_edit();
        assert_eq!(
            pool.usage(),
            Usage {
                local: 1,
                unleased: 1,
                reserved: 0
            }
        );
        drop(lease);
        assert!(pool.try_backlog(1).is_err());
        let mut turn = engine.turn(1);
        assert!(turn.offer(ask).is_none());
        drop(edit);
        assert!(pool.try_backlog(2).is_err(), "queued engine owns next turn");
        assert!(turn.offer(ask).is_some());
        assert!(pool.try_backlog(3).is_err(), "engine reserved the slot");
        turn.finish(None);
        assert!(pool.try_backlog(4).is_ok());
        assert_eq!(pool.usage(), Usage::default());
    }

    #[test]
    fn edits_block_backlog_and_unwinding_releases_both_charges() {
        let pool = one();
        let edit = pool.running_edit();
        assert!(pool.try_backlog(0).is_err());
        drop(edit);
        assert!(
            std::panic::catch_unwind(|| {
                let _lease = pool.try_backlog(0).unwrap();
                let _edit = pool.running_edit();
                panic!("interrupted part");
            })
            .is_err()
        );
        assert_eq!(pool.usage(), Usage::default());
        assert!(pool.register().is_some());
    }
}
