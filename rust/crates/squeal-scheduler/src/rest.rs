//! 032-585. A test whose runs are refused again and again, for example since
//! it writes a file it reads. Nobody can tell such a write from an edit made
//! during the same run, so the file is never given up: its next run waits,
//! each time longer. That can delay an edit, but not lose it.
use super::*;
use queue::Wake;
use std::sync::Arc;

/// The names in the worktree itself, and which look last found them moved.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Names {
    text: Arc<str>,
    moved: u64,
}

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
    /// Its group has no moment of its own, so only somebody who asks ends it.
    Asked,
}

/// What a refused run of a resting file must tell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Resting {
    /// Refused runs in a row, with this one.
    pub runs: u32,
    /// From the end of this run to the start of the next. None in a manual or
    /// commit group: the file runs when somebody asks again.
    pub wait_ms: Option<u64>,
    /// It waits for other names in the worktree itself, or for an edit: at
    /// these it has had its runs.
    pub names: bool,
}

fn wait_ms(refused: u32) -> u64 {
    let doubled = refused.saturating_sub(AT_ONCE).min(16);
    (FIRST_MS << doubled).min(LONGEST_MS)
}

impl Entry {
    /// One more refused run. The next one follows at once or after a rest, and
    /// does not follow a rest by itself if it was `asked` for. `names`: only
    /// those moved during the run, which began at these.
    pub(super) fn refuse(&mut self, asked: bool, names: Option<&Arc<str>>) {
        self.refused = self.refused.saturating_add(1);
        self.by_names = names.is_some();
        if let Some(names) = names.filter(|n| !self.tried.contains(n)) {
            self.tried.push(names.clone());
        }
        if self.refused >= AT_ONCE {
            self.phase = Phase::Unknown;
            self.rest = Some(if asked { Rest::Asked } else { Rest::Due });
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

    /// One run, after which it rests again if that is refused too.
    pub(super) fn end_rest(&mut self) {
        if self.rest.is_some() {
            self.rested();
        }
    }

    /// Somebody asks for a run: the file starts anew.
    pub(super) fn wake(&mut self) {
        self.end_rest();
        self.refused = 0;
        self.by_names = false;
        self.tried.clear();
    }

    pub(super) fn count_on(&mut self, old: &Entry) {
        self.refused = old.refused;
        self.by_names = old.by_names;
        self.tried.clone_from(&old.tried);
    }

    /// The key moved during a run of `old`. That run cannot be accepted, and
    /// nothing tells whether it moved the key itself. If something `outside`
    /// moved it and none is open, the rest starts again, whatever the names.
    pub(super) fn carry(
        &mut self,
        old: &Entry,
        asked: bool,
        outside: bool,
        names: Option<&Arc<str>>,
    ) {
        self.count_on(old);
        self.rest = old.rest;
        match old.phase {
            Phase::Running(_) => self.refuse(asked, names),
            Phase::Settled => self.refused = 0,
            Phase::Unknown if old.rest.is_some() => self.phase = Phase::Unknown,
            _ => (),
        }
        if !outside {
            return;
        }
        self.by_names = false;
        if !(asked || old.requested || old.commit_asked) && self.refused >= AT_ONCE {
            self.phase = Phase::Unknown;
            self.rest = Some(Rest::Due);
        }
    }
}

impl Scheduler {
    /// Does this work run only when somebody asks, or at a commit?
    pub(super) fn asked_only(&self, work: &Work) -> bool {
        work.group.is_some_and(|g| {
            let moment = self.groups.get(&g).map(|g| g.policy.moment);
            matches!(moment, Some(Moment::Manual | Moment::Commit))
        })
    }

    /// Call it before a step, `enqueue` and `finish`: the names that a test
    /// finds in the worktree itself, and which look last found them moved.
    pub fn note_names(&mut self, text: Option<&Arc<str>>, moved: u64) {
        if self.names.moved != moved {
            let text = text.cloned().unwrap_or_default();
            self.names = Names { text, moved };
        }
    }

    /// The names at the start of this run, if nothing else of the key of its
    /// file can have moved since.
    pub(super) fn names_moved(&self, f: &Flight, now: &Work) -> Option<Arc<str>> {
        let sent = f.selected.get(&now.id)?;
        let only = f.names.moved != self.names.moved && now.same_but_names(sent);
        only.then(|| f.names.text.clone())
    }

    /// `names_moved` for the run of this file that is open.
    pub(super) fn moved_names(&self, now: &Work) -> Option<Arc<str>> {
        let Phase::Running(run) = self.files.get(&now.id)?.phase else {
            return None;
        };
        self.names_moved(self.flights.get(&run)?, now)
    }

    /// Its runs were refused, and none is open or queued now.
    pub fn rests(&self, id: FileId) -> bool {
        self.files.get(&id).is_some_and(|e| e.rest.is_some())
            && self.state(id).is_some_and(|(_, p)| p == Phase::Unknown)
    }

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
        let flight = self.flights.get(&run)?;
        let names = match entry.phase {
            Phase::Running(_) => self.names_moved(flight, &entry.work).is_some(),
            _ => entry.by_names,
        };
        (runs >= AT_ONCE).then(|| Resting {
            runs,
            names,
            wait_ms: (!self.asked_only(&entry.work)).then(|| wait_ms(runs)),
        })
    }

    /// What refused the runs of this file should not do so any more. Its next
    /// run shows that, after the shortest rest.
    pub fn rest_briefly(&mut self, id: FileId) {
        if let Some(entry) = self.files.get_mut(&id).filter(|e| e.rest.is_some()) {
            entry.refused = AT_ONCE;
        }
    }

    /// Repeated env-only writes will not settle by waiting longer. A new
    /// key or an explicit request wakes the file as usual.
    pub fn wait_for_edit(&mut self, id: FileId) {
        if let Some(entry) = self.files.get_mut(&id).filter(|e| e.rest.is_some()) {
            entry.rest = Some(Rest::Asked);
        }
    }

    /// The files that will run again, but not now.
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
                Rest::Asked => continue,
            };
            // Two tests that both leave names there for a while would run each
            // other for ever. While others run, nothing says who made them.
            let had = entry.by_names
                && (!self.flights.is_empty() || entry.tried.contains(&self.names.text));
            if until <= now && had {
                entry.rest = Some(Rest::Until(until));
            } else if until <= now {
                entry.rested();
            } else {
                entry.rest = Some(Rest::Until(until));
                wake.at(until);
            }
        }
    }
}
