//! What is known about a worktree's daemon, decided once from its facts
//! (`src/core/presence/decide.ts`, `findings.ts`): each decision at its first use only, reading
//! only the facts its rule asks for, in TypeScript's order.

use std::cell::OnceCell;

use squeal_store::StoreError;
use squeal_store::repos::{DaemonLiveness, DaemonRecord, daemon_liveness};

use crate::facts::{PresenceFacts, memo};
use crate::marks::{DaemonStart, StopMark, start_of};
use crate::stored::InFlightRun;
use crate::view::{MarkedStart, Short, StartMark, Stopping};
use crate::{FEED_LATE_MS, HANDOFF_BOUND_MS};

type Found<T> = Result<T, StoreError>;

/// Daemon presence at one moment (`Presence`): the facts, and each rule's decision.
pub struct Presence<'a> {
    pub facts: PresenceFacts<'a>,
    pub at: f64,
    marks: OnceCell<Option<DaemonStart>>,
    stop: OnceCell<Option<StopMark>>,
    stopping: OnceCell<Option<Stopping>>,
    start: OnceCell<Option<MarkedStart>>,
    died: OnceCell<Option<Vec<InFlightRun>>>,
    short: OnceCell<Option<Short>>,
    late: OnceCell<Option<f64>>,
    heartbeat_late: OnceCell<Option<f64>>,
}

impl<'a> Presence<'a> {
    /// `decidePresence`.
    pub fn new(facts: PresenceFacts<'a>, at: f64) -> Self {
        Self {
            facts,
            at,
            marks: OnceCell::new(),
            stop: OnceCell::new(),
            stopping: OnceCell::new(),
            start: OnceCell::new(),
            died: OnceCell::new(),
            short: OnceCell::new(),
            late: OnceCell::new(),
            heartbeat_late: OnceCell::new(),
        }
    }

    pub fn record(&self) -> Option<&'a DaemonRecord> {
        self.facts.record()
    }

    /// The heartbeat alone (`liveOf`).
    pub fn heartbeat(&self) -> DaemonLiveness {
        let row = self.facts.row;
        daemon_liveness(
            self.record(),
            self.at,
            row.and_then(|r| r.last_heartbeat_at),
        )
    }

    fn down(&self) -> bool {
        !self.heartbeat().is_alive()
    }

    pub fn shut_down(&self) -> Found<bool> {
        self.facts.shut_down()
    }

    /// The start the marks say, read with the last heartbeat (`Presence.marks`).
    pub fn marks(&self) -> Option<DaemonStart> {
        *self.marks.get_or_init(|| {
            let marks = self.facts.marks()?;
            start_of(marks, self.at, self.facts.last_heartbeat())
        })
    }

    /// A start mark that names a live process, or a spawn mark with the record cleared.
    pub fn start_current(&self) -> bool {
        match self.marks() {
            Some(DaemonStart::Locked { .. }) => true,
            Some(DaemonStart::Spawned { .. }) => self.record().is_none(),
            None => false,
        }
    }

    /// `heldStop`: the stop by request that holds by the store alone.
    pub fn stop(&self) -> Found<Option<StopMark>> {
        memo(&self.stop, || {
            if self.heartbeat().is_alive() {
                return Ok(None);
            }
            let Some(mark) = self.facts.stop()? else {
                return Ok(None);
            };
            if mark.until_start {
                return Ok(Some(mark));
            }
            let voided = self
                .facts
                .last_heartbeat()
                .is_some_and(|last| last > mark.at);
            Ok((!voided).then_some(mark))
        })
        .copied()
    }

    /// The stop holds and no start is current.
    pub fn stopped(&self) -> Found<bool> {
        Ok(!self.start_current() && self.stop()?.is_some())
    }

    /// `stoppingOf`.
    pub fn stopping(&self) -> Found<Option<&Stopping>> {
        memo(&self.stopping, || self.read_stopping()).map(Option::as_ref)
    }

    fn read_stopping(&self) -> Found<Option<Stopping>> {
        if self.facts.row.is_none() {
            return Ok(None);
        }
        let Some(daemon) = self.record() else {
            let Some(claim) = self.facts.claim()? else {
                return Ok(None);
            };
            if self.at >= claim.bound_at {
                return Ok(None);
            }
            let units: Vec<u16> = claim.from.units().collect();
            let cut = units
                .iter()
                .position(|&u| u == u16::from(b'@'))
                .unwrap_or(0);
            let from = if cut == 0 {
                claim.from.clone()
            } else {
                claim.from.slice(0, cut)
            };
            let to = Some((claim.to.clone(), claim.bound_at));
            return Ok(Some(Stopping {
                from,
                since: claim.at,
                to,
                overdue: false,
            }));
        };
        if !self.shut_down()? {
            return Ok(None);
        }
        if self.down() {
            match self.marks() {
                Some(DaemonStart::Locked { .. }) => return Ok(None),
                None if self.facts.lock_free() => return Ok(None),
                _ => {}
            }
        }
        let since = self
            .facts
            .exit_note_at()?
            .unwrap_or(daemon.heartbeat_at as f64);
        let incarnation = self.facts.incarnation()?;
        let handoff = self
            .facts
            .claim()?
            .filter(|c| Some(&c.from) == incarnation.as_ref());
        let bound_at = handoff.map_or(since + HANDOFF_BOUND_MS, |c| c.bound_at);
        Ok(Some(Stopping {
            from: daemon.squeal_version.as_str().into(),
            since,
            to: handoff.map(|c| (c.to.clone(), c.bound_at)),
            overdue: self.at >= bound_at,
        }))
    }

    /// `startOfMarks`: while the heartbeat is down, a start by the marks.
    pub fn start(&self) -> Found<Option<MarkedStart>> {
        memo(&self.start, || {
            if !self.down() {
                return Ok(None);
            }
            let Some(start) = self.marks() else {
                return Ok(None);
            };
            let (since, mark) = match start {
                DaemonStart::Locked { since, .. } => (since, StartMark::Start),
                DaemonStart::Spawned { since } => (since, StartMark::Spawn),
            };
            let found = MarkedStart { since, mark };
            if self.record().is_none() {
                return Ok(self.stopping()?.is_none().then_some(found));
            }
            Ok((mark == StartMark::Start).then_some(found))
        })
        .copied()
    }

    /// Task 001-263: the recorded daemon died without shutting down; probes the lock.
    pub fn died(&self) -> Found<Option<&[InFlightRun]>> {
        memo(&self.died, || {
            if !self.down()
                || self.record().is_none()
                || self.shut_down()?
                || self.marks().is_some()
            {
                return Ok(None);
            }
            if !self.facts.lock_free() {
                return Ok(None);
            }
            Ok(Some(self.facts.in_flight()?.to_vec()))
        })
        .map(Option::as_deref)
    }

    /// `shortOf`.
    pub fn short(&self) -> Found<Option<&Short>> {
        memo(&self.short, || {
            let Some(daemon) = self.record() else {
                return Ok(None);
            };
            if !self.heartbeat().is_alive() || self.shut_down()? {
                return Ok(None);
            }
            let Some(mark) = self.facts.short()? else {
                return Ok(None);
            };
            if mark.of != self.facts.handoff_from(daemon)? {
                return Ok(None);
            }
            Ok(Some(Short {
                of: mark.of.clone(),
                version: mark.version.clone(),
                claimed: mark.claimed.clone(),
                since: mark.at,
            }))
        })
        .map(Option::as_ref)
    }

    /// `lateOf`: the time of the feed's last batch, while it is late.
    pub fn late(&self) -> Found<Option<f64>> {
        memo(&self.late, || {
            let Some(daemon) = self.record() else {
                return Ok(None);
            };
            if !self.heartbeat().is_alive() || self.stopping()?.is_some() {
                return Ok(None);
            }
            let Some(since) = self.facts.feed_delivered()? else {
                return Ok(None);
            };
            let fresh = since < daemon.started_at as f64 || self.at - since <= FEED_LATE_MS;
            Ok((!fresh).then_some(since))
        })
        .copied()
    }

    /// Row 011-276: a late heartbeat nothing else explains, its age; probes the lock.
    pub fn heartbeat_late(&self) -> Found<Option<f64>> {
        memo(&self.heartbeat_late, || {
            let Some(daemon) = self.record() else {
                return Ok(None);
            };
            if !self.down()
                || self.shut_down()?
                || self.start()?.is_some()
                || self.stopped()?
                || self.died()?.is_some()
            {
                return Ok(None);
            }
            Ok(Some(self.at - daemon.heartbeat_at as f64))
        })
        .copied()
    }
}
