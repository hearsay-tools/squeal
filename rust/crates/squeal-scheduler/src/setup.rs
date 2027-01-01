//! 032-1415. The files of a project whose global setup failed. As in the stable
//! (`failStartup`), a broken setup starts once for each change of the files: what
//! else is queued behind it does not try it again.
use super::*;

/// How often in a row a broken setup starts again for what changed during its
/// last start. An edit made then must get its start, but the setup can write
/// files itself, and would start itself for ever.
const CATCH_UPS: u8 = 3;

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
                let of_run =
                    e.phase == Phase::Unknown && e.rest.is_none() && f.selected.contains_key(id);
                if of_run || e.phase == Phase::Queued && !apart {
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
        }
        for &project in &said.started {
            self.broken.remove(&(project, group));
            self.caught_up.remove(&project);
        }
        for &project in &said.failed {
            self.broken.insert((project, group));
        }
    }

    /// What waits for a setup to work. Not a second look: its file has a result,
    /// and that one stands until the look.
    pub fn held_by_setup(&self) -> impl Iterator<Item = FileId> {
        let held = self.files.iter().filter(|(_, e)| e.blocked());
        held.filter(|(_, e)| !e.work.second).map(|(&id, _)| id)
    }

    /// All that changed while it ran gets one start together. After `end_setups`, for a run that says nothing of its setups too.
    pub(super) fn catch_up_setups(&mut self, f: &Flight) {
        if self.changes == f.changes {
            return;
        }
        let projects: BTreeSet<u32> = f.tier.files.iter().map(|id| id.project).collect();
        for project in projects {
            let failed = (f.setups.as_ref()).is_some_and(|s| s.failed.contains(&project));
            if !failed || self.catches_up(project) {
                self.retry_setups(|p| p == project);
            }
        }
    }

    fn catches_up(&mut self, project: u32) -> bool {
        let starts = self.caught_up.entry(project).or_default();
        *starts = starts.saturating_add(1);
        *starts <= CATCH_UPS
    }

    /// The files changed, so each broken setup gets one more start. While one
    /// runs, the change can be its own, and waits for its end.
    pub(super) fn change_setups(&mut self) {
        self.changes += 1;
        let runs = self.broken_runs();
        self.caught_up.retain(|p, _| runs.contains(p));
        self.retry_setups(|p| !runs.contains(&p));
    }

    /// Projects with an open run whose setup failed the last time.
    fn broken_runs(&self) -> BTreeSet<u32> {
        (self.flights.values().chain(self.waiting.values()))
            .flat_map(|f| f.tier.files.iter().map(|id| (id.project, f.group())))
            .filter(|of| self.broken.contains(of))
            .map(|(project, _)| project)
            .collect()
    }

    /// As if the revision had come before the end of that run.
    pub(super) fn change_late(&mut self) {
        self.changes += 1;
        let runs = self.broken_runs();
        let broken: BTreeSet<u32> = self.broken.iter().map(|&(project, _)| project).collect();
        for project in broken.difference(&runs) {
            if self.catches_up(*project) {
                self.retry_setups(|p| p == *project);
            }
        }
    }

    fn retry_setups(&mut self, of: impl Fn(u32) -> bool) {
        for (id, e) in &mut self.files {
            if e.blocked() && of(id.project) {
                e.end_rest();
            }
        }
    }
}
