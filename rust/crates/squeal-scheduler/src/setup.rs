//! 032-1415. The files of a project whose global setup failed. As in the stable
//! (`failStartup`), a broken setup starts once for each change of the files: what
//! else is queued behind it does not try it again.
use super::*;

/// Project and check.
pub(super) type Setup = (u32, Option<u32>);

/// Starts after the first one, in a row. A setup that writes one of its own
/// inputs looks like somebody who repairs it each time.
pub(super) const IN_A_ROW: u8 = 4;

/// What a run said of the setups of its projects.
pub(super) struct Setups {
    failed: BTreeSet<u32>,
    started: BTreeSet<u32>,
    /// Its process was a new one.
    fresh: bool,
}

impl Entry {
    pub(super) fn blocked(&self) -> bool {
        self.rest == Some(rest::Rest::Setup)
    }
}

impl Scheduler {
    /// Call it before `finish` of the same run. `fresh`: this run started the
    /// process that it ran in.
    pub fn note_setups(
        &mut self,
        run: RunId,
        failed: BTreeSet<u32>,
        started: BTreeSet<u32>,
        fresh: bool,
    ) {
        let f = self.flights.get_mut(&run);
        if let Some(f) = f.or_else(|| self.waiting.get_mut(&run)) {
            f.setups = Some(Setups {
                failed,
                started,
                fresh,
            });
        }
    }

    pub(super) fn end_setups(&mut self, f: &Flight) {
        let Some(said) = &f.setups else { return };
        let group = f.group();
        for (id, e) in &mut self.files {
            // The tests outside the checks have a process of their own. It can
            // hold what a check's setup wants, and then they go on without it.
            let apart = e.work.group.is_none() && group.is_some();
            if said.failed.contains(&id.project) {
                let of_run = f.selected.contains_key(id);
                if of_run {
                    e.forgive(); // None of its tests ran, so none was refused.
                }
                if of_run && e.phase == Phase::Unknown || e.phase == Phase::Queued && !apart {
                    e.phase = Phase::Unknown;
                    e.rest = Some(rest::Rest::Setup);
                    e.batch = None;
                }
            } else if said.started.contains(&id.project)
                && e.blocked()
                // An older process says nothing of the setup of a new one.
                && (e.work.group == group || said.fresh)
            {
                e.end_rest();
            }
            // Its project can also have no setup at all.
            let told = e.phase == Phase::Settled && f.selected.contains_key(id);
            if told || said.started.contains(&id.project) {
                self.works.insert((id.project, group));
            }
        }
        self.again.retain(|p, _| !said.started.contains(p));
        for &project in &said.failed {
            // What took this one away can have taken the others too.
            if self.works.remove(&(project, group)) {
                self.works.clear();
            }
        }
    }

    /// What waits for a setup to work. Not a second look: its file has a result,
    /// and that one stands until the look.
    pub fn held_by_setup(&self) -> impl Iterator<Item = FileId> {
        let held = self.files.iter().filter(|(_, e)| e.blocked());
        held.filter(|(_, e)| !e.work.second).map(|(&id, _)| id)
    }

    /// The files changed. `sure`: after the last broken setup ended. Then each
    /// broken setup gets a start. But a setup can write files before it fails, so
    /// a change while one may do so is no reason. Its inputs are one always:
    /// `repaired` names the projects whose setup starts with a changed file.
    pub(super) fn change_setups(&mut self, sure: bool, repaired: BTreeSet<u32>) {
        self.unsure = !sure || self.may_fail();
        self.repaired.extend(repaired);
        self.start_repaired();
        if !self.unsure {
            self.again.clear();
            self.retry_setups(|_| true);
        }
    }

    /// A start for each setup whose inputs changed, after the one that is open.
    pub(super) fn start_repaired(&mut self) {
        let runs = self.flights.values().chain(self.waiting.values());
        let files = runs.flat_map(|f| &f.tier.files);
        let open: BTreeSet<_> = files.map(|id| id.project).collect();
        for project in std::mem::take(&mut self.repaired) {
            if open.contains(&project) {
                self.repaired.insert(project);
                continue;
            }
            let starts = self.again.entry(project).or_default();
            if *starts < IN_A_ROW {
                *starts += 1;
                self.retry_setups(|p| p == project);
            }
        }
    }

    /// Is there a run whose setup has not worked the last time?
    fn may_fail(&self) -> bool {
        let mut runs = self.flights.values().chain(self.waiting.values());
        runs.any(|f| {
            let mut of = f.tier.files.iter().map(|id| (id.project, f.group()));
            of.any(|of| !self.works.contains(&of))
        })
    }

    fn retry_setups(&mut self, of: impl Fn(u32) -> bool) {
        for (id, e) in &mut self.files {
            if e.blocked() && of(id.project) {
                e.end_rest();
            }
        }
    }
}
