//! One synchronous analysis part, beside the registration's engine. Never
//! reserve a registration or carry a lock across provider or writer calls.
use super::Capacity;

#[must_use = "keep the charge until the part ends"]
pub struct AnalysisPermit {
    pool: Capacity,
    edit: bool,
}

impl Capacity {
    /// Try one local worker, respecting engine reservations and live waiters.
    /// `now` uses the clone's turn clock. On refusal return the pool limit for
    /// status. The caller schedules its retry, without leaving a waiter behind.
    pub fn try_backlog(&self, now: u64) -> Result<AnalysisPermit, usize> {
        let mut state = self.state.lock().unwrap();
        state.waiting.retain(|w| w.expires > now);
        if !state.waiting.is_empty() || state.free(self.limit) == 0 {
            return Err(self.limit);
        }
        state.analysis.local += 1;
        Ok(AnalysisPermit {
            pool: self.clone(),
            edit: false,
        })
    }

    /// Edits may exceed the pool limit, but reduce future offers immediately.
    pub fn running_edit(&self) -> AnalysisPermit {
        self.state.lock().unwrap().analysis.unleased += 1;
        AnalysisPermit {
            pool: self.clone(),
            edit: true,
        }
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
