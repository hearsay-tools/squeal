//! 032-1415. The files of a project whose global setup failed. As in the stable
//! (`failStartup`), a broken setup starts once for each change of the files: what
//! else is queued behind it does not try it again.
use super::*;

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
        // All that changed while it ran gets one start together. What changes
        // during that one waits for the next change: the setup can write files
        // itself, and would start itself for ever.
        for &project in &said.started {
            self.broken.remove(&(project, group));
            self.caught_up.remove(&project);
        }
        for &project in &said.failed {
            self.broken.insert((project, group));
        }
    }

    /// After `end_setups`, for a run that says nothing of its setups too.
    pub(super) fn catch_up_setups(&mut self, f: &Flight) {
        if self.changes == f.changes {
            return;
        }
        let projects: BTreeSet<u32> = f.tier.files.iter().map(|id| id.project).collect();
        for project in projects {
            let failed = (f.setups.as_ref()).is_some_and(|s| s.failed.contains(&project));
            if !failed || self.caught_up.insert(project) {
                self.retry_setups(|p| p == project);
            }
        }
    }

    /// The files changed, so each broken setup gets one more start. While one
    /// runs, the change can be its own, and waits for its end.
    pub(super) fn change_setups(&mut self) {
        self.changes += 1;
        let runs = self.broken_runs();
        self.caught_up.retain(|p| runs.contains(p));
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
            if self.caught_up.insert(*project) {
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
