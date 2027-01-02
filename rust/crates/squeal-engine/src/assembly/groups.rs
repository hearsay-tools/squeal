//! Named requests use promotion. Group requests stay on group lanes.
use super::*;
use squeal_scheduler::Origin;

impl WorktreeEngine {
    /// Promote a named request, including an unseen baseline miss. No remote fallback.
    pub fn request(&mut self, files: &[TestFileRef], until: u64) -> io::Result<()> {
        if self.remote().is_some_and(|r| r.dormant()) || !self.remote.owed.is_empty() {
            let answer = self.wake_remote(true);
            if answer.is_ok() || self.remote().is_some_and(|r| r.waits_for_lease()) {
                self.remote.owed.push((files.to_vec(), until));
            }
            return answer.map_err(io::Error::other);
        }
        if let Some(remote) = self.remote() {
            remote.reach_now();
        }
        self.request_local(files, Some(until), false, false)
    }

    /// Join or enqueue a broad wait without promoting it onto the named batch lane.
    pub fn request_backlog(&mut self, files: &[TestFileRef]) -> io::Result<()> {
        self.wake_remote(false).map_err(io::Error::other)?;
        self.request_local(files, None, false, false)?;
        self.scheduler.release_catch_up(None);
        Ok(())
    }

    /// A named wait's source readers (spec 032 D15, 011 C15, 024 D1): at
    /// the wait's pinned revision, move up fast work already queued at the
    /// key the wait read; with `release`, end catch-up's quiet wait. Never
    /// enqueues, records a request or opens a group's moment, so a manual,
    /// commit or paused group's reader stays for its own moment or run.
    /// A moved revision moves and releases nothing. Returns the count moved.
    pub fn move_up(
        &mut self,
        revision: i64,
        files: &[(TestFileRef, String)],
        release: bool,
    ) -> io::Result<usize> {
        let control = self.control();
        if !control.ready || control.quiet {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        if control.revision != revision {
            return Ok(0);
        }
        let ids: Vec<_> = files
            .iter()
            .filter_map(|(file, key)| {
                let id = self.inventory.id(&self.ledger, file)?;
                (self.inventory.key(&self.ledger, file) == key.as_str())
                    .then_some((id, key.as_str()))
            })
            .collect();
        let moved = self.scheduler.move_up(&ids);
        if release {
            self.scheduler.release_catch_up(None);
        }
        self.nudge_pending();
        Ok(moved)
    }

    /// Whether one of these files, at the key its reader saw, is still queued
    /// or running at `revision` (032-642). A result leaves neither before it
    /// is stored. One with a result holds until its walk is made here
    /// (032-1425). A group's file that waits for its moment holds no one, and
    /// a sleeping remote runs nothing: a full look has to see it and wake it.
    /// With `ANY_KEY` its reader saw that somebody wrote in a folder that it
    /// lists, and it is held until it has a result after that, whatever is edited
    /// meanwhile (032-1394).
    /// `None` while the inventory is not ready, as during the look after a
    /// run: nobody can prove a verdict yet, but soon.
    pub fn holding(&self, revision: i64, files: &[(TestFileRef, String)]) -> Option<bool> {
        let control = self.status_view().control();
        if self.remote().is_some_and(|r| r.dormant()) {
            return Some(false);
        }
        if !control.ready {
            return None;
        }
        let held = !control.quiet
            && !control.conflict
            && control.hold_until.is_none()
            && files.iter().any(|(file, key)| {
                let Some(id) = self.inventory.id(&self.ledger, file) else {
                    return false;
                };
                let any = key == crate::ANY_KEY;
                if any && self.awaited_folder(file).is_some() {
                    return true;
                }
                let same = || self.inventory.key(&self.ledger, file) == key.as_str();
                (any || control.revision == revision && same())
                    && !self.scheduler.looks_again(id)
                    && match self.scheduler.state(id) {
                        Some((_, Phase::Queued)) => !self.scheduler.awaits_moment(id),
                        Some((_, Phase::Running(_))) => true,
                        Some((_, Phase::Settled)) => self.has_unconfirmed(file),
                        _ => false,
                    }
            });
        // The result of another run is being judged: a full look proves nothing.
        (held || !control.judging).then_some(held)
    }

    /// Request a fresh dispatch even for settled keys. For isolated local
    /// kit plays only: never replace an active flight or wake a remote.
    /// `until` is the promotion deadline, not a bypass of holds or claims.
    pub fn request_forced(&mut self, files: &[TestFileRef], until: u64) -> io::Result<()> {
        if !self.flights.is_empty() || self.remote().is_some() {
            return Err(io::Error::other(
                "forced dispatch requires an idle local engine",
            ));
        }
        self.request_local(files, Some(until), true, false)
    }

    /// Re-run settled inputs through normal live admission (including remote
    /// placement, holds and claims). Unlike a named wait this never promotes
    /// a retry. Join an existing flight instead of replacing its scheduler row,
    /// but not a second look: its end is followed by a run of the asker's own.
    pub fn request_live_forced(&mut self, files: &[TestFileRef]) -> io::Result<()> {
        self.request_joined(files, true, false)
    }

    /// An ask of either kind above follows its files to the keys they have
    /// now. Runs that were refused before still count (032-585, 032-735).
    pub fn request_again(&mut self, files: &[TestFileRef], forced: bool) -> io::Result<()> {
        self.request_joined(files, forced, true)?;
        if !forced {
            self.scheduler.release_catch_up(None);
        }
        Ok(())
    }

    fn request_joined(
        &mut self,
        files: &[TestFileRef],
        forced: bool,
        again: bool,
    ) -> io::Result<()> {
        self.wake_remote(false).map_err(io::Error::other)?;
        if self.tentative_inventory() || !self.control().ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        // An unsent tier may still be handed back to lookup. Never join
        // a forced request to a run that has not won its claim yet.
        if forced
            && self
                .flights
                .iter()
                .any(|f| f.unsent.is_some() && f.files.iter().any(|file| files.contains(file)))
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        if forced {
            self.answer_anew(files);
        }
        self.request_local(files, None, forced, again)
    }

    fn request_local(
        &mut self,
        files: &[TestFileRef],
        until: Option<u64>,
        forced: bool,
        again: bool,
    ) -> io::Result<()> {
        // A pending write, reconciliation or recovery fences requests before
        // any mutation. Busy lets the client replay it (032-350); a request
        // for an unlisted file stays a terminal refusal.
        if !self.control().ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut ids = vec![];
        for f in files {
            let id = self
                .inventory
                .id(&self.ledger, f)
                .ok_or_else(|| io::Error::other(format!("not listed: {f:?}")))?;
            ids.push(id);
        }
        for (&id, file) in ids.iter().zip(files) {
            if matches!(self.scheduler.state(id), Some((_, Phase::Running(_)))) {
                // A forced ask needs its own run after a second look or a run
                // that waited aside. All other asks join this very flight.
                let looks = self.scheduler.looks_again(id) || self.waited_aside(id);
                if !(forced && looks) {
                    self.scheduler
                        .await_result(id, self.inventory.key(&self.ledger, file));
                    continue;
                }
            }
            // None of its runs counts now, and each would put off the end of that.
            // Who asks looks on, and asks again once the folder can be listed.
            if self.lists_hidden(file) {
                continue;
            }
            if forced
                || self
                    .scheduler
                    .state(id)
                    .is_none_or(|(_, phase)| phase == Phase::Unknown)
            {
                let mut work = self.work(&self.inventory, id, file);
                work.forced = forced;
                self.scheduler.enqueue(self.now, work, Origin::Backlog);
            }
            let key = self.inventory.key(&self.ledger, file);
            if again {
                self.scheduler.request_again(id, key);
            } else {
                self.scheduler.request(id, key);
            }
        }
        if let Some(until) = until {
            self.scheduler.promote(self.now, &ids, until);
        }
        self.planner_wake = None;
        if self.state == State::Quiet {
            self.reconcile();
        }
        Ok(())
    }

    /// Request every keyed miss of each named test group in this inventory.
    /// Return the number of files queued or joined. A rekey can supersede them.
    pub fn request_groups(&mut self, names: &[String]) -> io::Result<usize> {
        self.wake_remote(false).map_err(io::Error::other)?;
        if !self.control().ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut wanted: HashSet<_> = names.iter().map(String::as_str).collect();
        let mut owners = HashSet::new();
        for (id, group) in self.config.facts.groups().iter().enumerate() {
            if group.select_kind() != "lint"
                && group.name.as_str().is_some_and(|name| wanted.remove(name))
            {
                owners.insert(id);
            }
        }
        // Reject the whole request before changing any entry, including on reload.
        if owners.is_empty() || !wanted.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut queued = 0;
        let inventory = &self.inventory;
        for (id, _, key) in inventory.rows() {
            let runs = match inventory.saving(id, key, self.tentative_inventory()) {
                Saving::Elsewhere => self.remote().is_some(),
                // It was asked for, and its run says why no result is saved.
                Saving::Yes | Saving::NotYet(_) | Saving::Never(_) => true,
            };
            if !owners.contains(&inventory.owner(id)) || !runs || key.key.is_empty() {
                continue;
            }
            match self.scheduler.state(id).map(|(_, phase)| phase) {
                Some(Phase::Settled) => continue,
                Some(Phase::Running(_)) => {
                    self.scheduler.await_result(id, &key.key);
                    queued += 1;
                    continue;
                }
                Some(Phase::Queued) => (),
                Some(Phase::Unknown) | None => {
                    let file = inventory.file(&self.ledger, id);
                    let work = self.work(inventory, id, &file);
                    self.scheduler.enqueue(self.now, work, Origin::Backlog);
                }
            }
            queued += usize::from(self.scheduler.request(id, &key.key));
        }
        self.nudge_pending();
        if self.state == State::Quiet {
            self.reconcile();
        }
        Ok(queued)
    }

    /// Only a new, unreported HEAD ends catch-up, not a watch hint or checkout
    /// of an already reported SHA. Release through the acknowledged revision.
    pub fn commit_moment(&mut self) {
        self.scheduler
            .release_catch_up(Some(self.ledger.number() as u64));
        self.nudge_pending();
    }

    /// The caller selected these non-current commit-group files from this
    /// ready inventory. Request their current keys without promoting lanes.
    pub fn request_commit(&mut self, files: &[TestFileRef]) -> io::Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        self.wake_remote(false).map_err(io::Error::other)?;
        for file in files {
            let id = self
                .inventory
                .id(&self.ledger, file)
                .ok_or_else(|| io::Error::other(format!("not listed: {file:?}")))?;
            if self
                .scheduler
                .state(id)
                .is_none_or(|(_, phase)| phase == Phase::Unknown)
                // The commit's ask ends its rest, for one run (032-585).
                && !self.scheduler.rests(id)
            {
                let work = self.work(&self.inventory, id, file);
                self.scheduler.enqueue(self.now, work, Origin::Backlog);
            }
            self.scheduler
                .ask_commit(id, self.inventory.key(&self.ledger, file));
        }
        self.nudge_pending();
        Ok(())
    }

    /// A persisted waiting list alone is not evidence that a lane still runs.
    pub fn commit_asked(&self, file: &TestFileRef, key: &str) -> bool {
        self.inventory
            .id(&self.ledger, file)
            .is_some_and(|id| self.scheduler.commit_asked(id, key))
    }

    /// Compare a set of differences against the effective install. The
    /// first lock present on either side decides: if it differs, the lock
    /// alone proves drift (including deletion or fallback). Otherwise both
    /// sides chose it, and only its observed patch tree matters. A lower
    /// priority candidate cannot release or invalidate a commit group.
    pub fn environment_paths(&self, present: impl Fn(&str) -> bool) -> HashSet<&str> {
        let mut paths = HashSet::new();
        for p in self
            .inventory
            .index
            .iter()
            .flat_map(|i| i.projects.values())
        {
            paths.extend(
                p.environment
                    .descriptor
                    .files
                    .iter()
                    .map(|(path, _)| path.as_str()),
            );
            let mut probes = p.installed_inputs.iter().map(String::as_str);
            if let Some(lock) = probes.find(|path| !path.ends_with('/') && present(path)) {
                paths.insert(lock);
                if let Some(root) = probes.next().filter(|path| path.ends_with('/')) {
                    paths.insert(root);
                }
            }
        }
        paths
    }

    /// Invalidate a cached sleep only. The next step checks all lanes against
    /// idle, hold, moment, ordering and load. A quiet engine wakes if runnable.
    pub fn nudge_pending(&mut self) {
        self.planner_wake = None;
    }
}
