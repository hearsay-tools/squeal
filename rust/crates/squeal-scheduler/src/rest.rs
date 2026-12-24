//! 032-585. A test whose runs are refused again and again, for example since
//! it writes a file it reads. Nobody can tell such a write from an edit made
//! during the same run, so the file is never given up: its next run waits,
//! each time longer. That can delay an edit, but not lose it.
use super::*;
use queue::Wake;

/// So many refused runs in a row follow each other at once.
const AT_ONCE: u32 = 3;
const FIRST_MS: u64 = 30_000;
const LONGEST_MS: u64 = 600_000;

/// Until when a file rests. To the outside it is `Phase::Unknown` like one
/// that gets no more runs, so nothing waits for it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Rest {
    /// The time starts with the first step after its run has ended.
    Due,
    Until(u64),
}

/// What a refused run of a resting file must tell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Resting {
    /// Refused runs in a row, with this one.
    pub runs: u32,
    /// From the end of this run to the start of the next.
    pub wait_ms: u64,
}

fn wait_ms(refused: u32) -> u64 {
    let doubled = refused.saturating_sub(AT_ONCE).min(16);
    (FIRST_MS << doubled).min(LONGEST_MS)
}

impl Entry {
    /// One more refused run. The next one follows at once or after a rest.
    pub(super) fn refuse(&mut self) {
        self.refused = self.refused.saturating_add(1);
        if self.refused >= AT_ONCE {
            self.phase = Phase::Unknown;
            self.rest = Some(Rest::Due);
            self.batch = None;
        } else {
            self.phase = Phase::Queued;
        }
    }

    /// Back into the queue. What somebody asked for has been answered.
    fn rested(&mut self) {
        self.phase = Phase::Queued;
        self.rest = None;
        self.requested = false;
        self.commit_asked = false;
        self.lost_starts = 0;
    }

    /// Somebody asks for a run: the file starts anew.
    pub(super) fn wake(&mut self) {
        if self.rest.is_some() {
            self.rested();
        }
        self.refused = 0;
    }

    /// The key moved during a run of `old`. That run cannot be accepted, and
    /// nothing tells whether it moved the key itself.
    pub(super) fn carry(&mut self, old: &Entry) {
        self.refused = old.refused;
        self.rest = old.rest;
        match old.phase {
            Phase::Running(_) => self.refuse(),
            Phase::Unknown if old.rest.is_some() => self.phase = Phase::Unknown,
            _ => (),
        }
    }
}

impl Scheduler {
    /// Asked before `finish`: if this run is refused, does the file rest, and
    /// for how long? Also after a key that moved during the run.
    pub fn rests_if_refused(&self, run: RunId, id: FileId) -> Option<Resting> {
        let entry = self.files.get(&id)?;
        let runs = match entry.phase {
            Phase::Running(at) if at == run => entry.refused.saturating_add(1),
            _ if entry.rest.is_some() && self.flights.get(&run)?.selected.contains_key(&id) => {
                entry.refused
            }
            _ => return None,
        };
        (runs >= AT_ONCE).then(|| Resting {
            runs,
            wait_ms: wait_ms(runs),
        })
    }

    /// The files that will run again by themselves, but not yet.
    pub fn resting(&self) -> impl Iterator<Item = &Work> {
        (self.files.values())
            .filter(|e| e.rest.is_some())
            .map(|e| &e.work)
    }

    /// A step's first act. One wake time, no polling.
    pub(super) fn end_rests(&mut self, now: u64, wake: &mut Wake) {
        for (id, entry) in &mut self.files {
            let Some(rest) = entry.rest else { continue };
            if self.flights.values().any(|f| f.selected.contains_key(id)) {
                continue; // `finish` is an event of its own
            }
            let until = match rest {
                Rest::Due => now.saturating_add(wait_ms(entry.refused)),
                Rest::Until(at) => at,
            };
            if until <= now {
                entry.rested();
            } else {
                entry.rest = Some(Rest::Until(until));
                wake.at(until);
            }
        }
    }
}
