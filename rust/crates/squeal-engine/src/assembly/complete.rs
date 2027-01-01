use super::*;
use crate::keying::FileKey;
use std::time::Instant;
/// Results from the store that stand here.
type Peers = HashMap<TestFileRef, Known>;

impl WorktreeEngine {
    pub(super) fn refresh(&mut self) -> io::Result<Option<Index>> {
        // A worktree of only prepared projects deliberately has no hosts.
        if self.hosts.is_empty() && !self.config.hosts.is_empty() && !self.tentative_inventory() {
            return Err(io::Error::other("no runner host"));
        }
        if self.hosts.iter().any(|h| h.omitted().is_none()) {
            return Err(io::Error::other("host omitted test files"));
        }
        let moving = self.keys_move();
        let stand = self.names_stand();
        let observation = Observation {
            policy: &self.config.loaded.policy,
            producers: &self.scan.producers,
            environments: &self.scan.environments,
            closures: &self.scan.closures,
        };
        let ended = self.flights.iter_mut().filter(|f| !f.active());
        let mut others: Vec<_> = ended.map(|f| &mut f.others).collect();
        self.listing.set_moving(moving);
        self.listing.set_names_stand(stand);
        let start = Instant::now();
        let keyed = self.keying.refresh_for(
            &mut self.ledger,
            &mut self.listing,
            &observation,
            &mut others,
            !self.scan.left_out,
        );
        self.listing.set_names_stand(false);
        if self.keys_again(&keyed, start) {
            return Ok(None);
        }
        match keyed {
            // A file was saved under these keys. The next pass takes the edit
            // and the scan goes on from its walks. Only if that pass finds no
            // edit is it a fault, and then the hosts start again (032-550).
            Err(e)
                if e.kind() == io::ErrorKind::WouldBlock
                    && self.raced.replace(self.ledger.number()) != Some(self.ledger.number()) =>
            {
                Ok(None)
            }
            keyed => keyed,
        }
    }
    /// No inventory of this engine holds more than a first part.
    fn no_whole_inventory(&self) -> bool {
        self.inventory.index.is_none() || self.inventory.partial && self.first.is_cold()
    }
    /// Claims must not wait for a lookup the listing will skip. In particular,
    /// if a run is owed despite an own result at this key, it must run here.
    pub(super) fn may_lookup(&self, file: &TestFileRef, key: &str) -> bool {
        !self.forced(file)
            && self
                .outcomes
                .known(&self.ledger, file)
                .is_none_or(|k| !self.tentative_inventory() && k.key.as_deref() != Some(key))
    }
    /// What the store has for the keys that this listing moved: our own earlier
    /// result (032-655), or another worktree's. A result of our own stays at
    /// its key and gives way at any other (032-649). The human ruled on
    /// 2026-10-09 (001-170) that another worktree's failure is run here before
    /// it counts. At a first listing such files come second in the answer, as
    /// nothing else would run them (032-651). A forced run (`--force`, a retry)
    /// is not answered from the store. Any other request looks there first
    /// (`stored.rs`).
    /// Dormant listings have their own runtime-input proof.
    pub(super) fn peer_results(
        &mut self,
        index: &Index,
    ) -> io::Result<(Peers, HashSet<TestFileRef>)> {
        let Some(read) = &self.remote.lookup.results else {
            return Ok(Default::default());
        };
        self.later.rejected.clear();
        let mut files = Vec::new();
        let mut at_first = HashSet::new();
        let cold = self.no_whole_inventory();
        let before = self.inventory.index.as_ref();
        for c in &self.scan.closures {
            let f = &c.test_file;
            let Some(key) = index.get(&self.ledger, f) else {
                continue;
            };
            // A runner that failed at start gets the same lookup when it returns,
            // and so does a file whose result came to the store later (032-1085),
            // unless it runs here: another's result would cost that run its place.
            let returning = cold || self.returning(&f.project);
            let here = self.phase(f);
            let runs = matches!(here, Some(Phase::Running(_)));
            let first = returning || !runs && self.later.wants(f);
            if !self.may_lookup(f, &key.key)
                || !first
                    && !self.look.contains(f)
                    && before
                        .and_then(|i| i.get(&self.ledger, f))
                        .is_some_and(|b| b.key == key.key)
                || self.scan.incomplete.contains_key(f)
            {
                continue;
            }
            if !self.tentative_inventory() {
                let part = self.scan.parts[&f.project] as usize;
                // node:test omits imports for an incomplete static closure.
                // Its observed dynamic loads can differ between worktrees even
                // at the same key. Jest, by contrast, never supplies imports.
                if !self.stands_at(index, part, &f.project, key)
                    || (self.config.hosts[part].at().missing_imports_block_reuse()
                        && c.imports.is_none())
                {
                    continue;
                }
            }
            // A file that waits for its turn here needs no second reason to run.
            if returning || first && here != Some(Phase::Queued) {
                at_first.insert(f.clone());
            }
            files.push((f.clone(), key.key.clone()));
        }
        if files.is_empty() {
            return Ok(Default::default());
        }
        let mut hits = match read(&files) {
            Ok(hits) => hits,
            // The tests run here then.
            Err(_) if !cold => Default::default(),
            Err(e) => return Err(e),
        };
        let (mut inherited, mut held) = (HashMap::new(), HashSet::new());
        for (f, key) in files {
            if let Some(id) = self.inventory.id(&self.ledger, &f) {
                self.scheduler.looked_up(id, &key);
            }
            let Some(k) = hits.remove(&f).filter(|k| self.whole(&key, k)) else {
                continue;
            };
            if self.counts_here(&k) {
                inherited.insert(f, k);
            } else {
                if self.claim_before_send && !self.tentative_inventory() {
                    self.later.rejected.insert(f.clone(), (key, k.run.run_id));
                }
                if at_first.contains(&f) {
                    held.insert(f);
                }
            }
        }
        Ok((inherited, held))
    }
    fn phase(&self, file: &TestFileRef) -> Option<Phase> {
        let id = self.inventory.id(&self.ledger, file)?;
        self.scheduler.state(id).map(|(_, phase)| phase)
    }
    pub(super) fn whole(&self, key: &str, k: &Known) -> bool {
        // A dormant listing does not say where our own run was.
        (k.run.worktree != self.worktree || !self.tentative_inventory())
            && !key.is_empty()
            && k.key.as_deref() == Some(key)
            && (k.states.iter()).any(|s| s.check == crate::outcomes::Check::File)
            && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
    }
    /// Not another worktree's failure (001-170).
    pub(super) fn counts_here(&self, k: &Known) -> bool {
        k.run.worktree == self.worktree || k.states.iter().all(|s| s.outcome != Outcome::Fail)
    }
    /// Whether a stored result at this key may stand for a run on this part.
    pub(super) fn stands_at(
        &self,
        index: &Index,
        part: usize,
        project: &str,
        key: &FileKey,
    ) -> bool {
        let environment = &index.projects[project].environment;
        self.hosts[part].takes_stored_results(&environment.descriptor)
            && index.is_current(&self.ledger, key)
            && self.installs.one(&environment.hash)
    }
    pub(super) fn forced(&self, file: &TestFileRef) -> bool {
        let id = self.inventory.id(&self.ledger, file);
        let here = id.and_then(|id| self.scheduler.state(id));
        here.is_some_and(|(w, phase)| w.forced && phase == Phase::Queued)
            || self.first.asked(&self.ledger, file)
    }
    pub(super) fn key(&mut self) -> io::Result<()> {
        if let Some(index) = self.refresh()? {
            if !self.check_project_nodes() {
                return Ok(());
            }
            if self.runners_are_behind(&index) {
                return Ok(());
            }
            if let Some(kit) = &mut self.kit {
                kit.capture(&self.ledger, &self.scan, &index, &self.inventory)?;
            }
            if !self.tentative_inventory() {
                for (project, key) in &index.projects {
                    let install = self.scan.admissions.get(project);
                    let install = install.and_then(|a| a.local_selection());
                    self.installs.note(&key.environment.hash, install);
                }
                let cold = self.no_whole_inventory();
                let (inherited, held) = self.peer_results(&index)?;
                self.remote.lookup.inherited = inherited;
                self.look.clear();
                if !self.scan.left_out {
                    self.later.looked();
                }
                for f in &held {
                    if !cold && !self.returning(&f.project) {
                        self.later.confirms(f);
                    }
                }
                self.owe(held);
            }
            let mut next = self.inventory.replace(
                self.first.before.as_ref(),
                &self.scan,
                index,
                &mut self.ledger,
                &self.config,
            )?;
            if !self.tentative_inventory() {
                self.linked.users.clear();
            }
            next.cuts = std::mem::take(&mut self.scan.cuts);
            next.partial = self.scan.left_out;
            next.lanes = next
                .partial
                .then(|| std::sync::Arc::new(first::Lanes::of(&self.scan)));
            self.keep_restored(&mut next);
            self.publishing = Some(next);
            self.stop_proving();
            // It proves the runs that ended before it, and only those.
            if !self.flights.iter().any(|f| f.covered) {
                let whole = !self.scan.left_out && !self.tentative_inventory();
                self.release_scan();
                if whole && self.walks.asked_store() {
                    self.keep_walks_for_others();
                }
            }
            self.state = State::Publish;
            self.submit()?;
        } else {
            self.listing.watch_extras(&self.ledger, &mut self.watch)?;
            self.watch.look_after_run();
        }
        Ok(())
    }
    // With no completed file, record Unknown against the failed selection
    // before rediscovery changes its key. Never accept partial evidence this
    // way. The caller must withdraw readiness before staging the result.
    pub(super) fn can_record_empty_crash(&self) -> bool {
        self.published()
            && self.flights.iter().filter(|f| !f.aside).count() == 1
            && self.flights.first().is_some_and(|f| {
                !f.active()
                    && f.empty_crash()
                    && f.owned.is_none()
                    && matches!(self.hosts[f.part], Host::Js(_))
            })
    }

    /// Eligibility only. The owner still compares disk and environment,
    /// then fences the checkpoint against shared updates before and after it.
    pub fn can_join_checkpoint(&self) -> bool {
        self.control().executing && self.current_flights()
    }

    pub(super) fn current_flights(&self) -> bool {
        self.current_inventory() && self.flights.iter().all(|f| self.current_flight(f))
    }

    pub(super) fn is_current(&self, sequence: u64) -> bool {
        self.current_inventory()
            && self
                .flights
                .iter()
                .any(|f| f.sequence == sequence && self.current_flight(f))
    }

    fn current_inventory(&self) -> bool {
        self.settled_inventory() && self.can_confirm_refresh()
    }

    pub(super) fn settled_inventory(&self) -> bool {
        self.state == State::Ready
            && self.published()
            && self.changed.is_empty()
            && self.invalidations.is_empty()
            && !self.withdraw_next
            && self
                .inventory
                .index
                .as_ref()
                .is_some_and(|i| i.fresh(&self.ledger))
    }

    fn current_flight(&self, f: &Flight) -> bool {
        f.epoch == self.ledger.epoch() && self.stood(f)
    }

    /// Nothing has moved since this run started, and the published keys are
    /// the ones it ran on. A look that found nothing moves the epoch, but no
    /// withdrawal: the listing for another run proves this one too (032-602).
    fn stood(&self, f: &Flight) -> bool {
        let index = self.inventory.index.as_ref().unwrap();
        f.withdrawals == self.withdrawals
            && !f.bar_all
            && f.barred.is_empty()
            && f.by_run.is_empty()
            && !f.cutting()
            && self.current_host(f)
            && (f.active() || f.clean())
            && f.tier.files.iter().zip(&f.files).all(|(&id, file)| {
                self.inventory.id(&self.ledger, file) == Some(id)
                    && self.inventory.part(id) == f.part
                    && self
                        .scheduler
                        .state(id)
                        .is_some_and(|(_, phase)| phase == Phase::Running(f.tier.id))
                    && index.get(&self.ledger, file).is_some_and(|key| {
                        // A run of a file that saves no result waits for a
                        // new list, as any run whose keys may have moved.
                        self.inventory.saving(id, key, false).keeps_key()
                            && self
                                .scheduler
                                .selected(f.tier.id, id)
                                .is_some_and(|work| work.key == key.key)
                    })
            })
    }

    // The warm adapter is the listing session itself. If it was detached
    // for a relist, the replacement cannot vouch for it. A beside session
    // passed the same verified HostStarted identity at launch. Both must
    // independently report the published environment at completion.
    fn current_host(&self, f: &Flight) -> bool {
        if f.paired_batch && !f.active() && !self.environment_matches(f) {
            return false;
        }
        match &f.owned {
            None => !f.beside,
            Some(host @ Host::Js(_)) if f.beside_batch() => {
                host.healthy() && host.omitted().is_some() && host.pid() != self.hosts[f.part].pid()
            }
            _ => false,
        }
    }

    pub(super) fn environment_matches(&self, f: &Flight) -> bool {
        f.observed_env.as_ref().is_some_and(|env| {
            self.cache
                .get(&f.part)
                .is_some_and(|part| part.matches(env))
        })
    }

    pub(super) fn can_verify_tier(&self) -> bool {
        self.settled_inventory()
            && self.can_ask(true)
            && self.flights.first().is_some_and(|f| {
                // A run on another machine than the listing's gets its key there.
                let keyed = f.others.values().all(|o| o.key.is_some());
                !f.active() && keyed && self.stood(f) && self.selected(f)
            })
    }

    /// The run that ended could be judged, but for names that the watch told of
    /// and no look has read yet (032-1401). They get a narrow look first, and if
    /// it finds nothing, the look that judges the run begins after it. What
    /// needs a whole look is no such name: lost events, a new watch, `.git`.
    pub(super) fn only_hints_wait(&mut self) -> bool {
        let names = self.deferred.as_ref().is_some_and(|b| b.only_names());
        if !names || self.watch.needs_rearm() || self.now < self.looks.again {
            return false;
        }
        // Every other condition is the one of a run that nothing waits for.
        let hints = self.deferred.take();
        let can = self.can_verify_tier();
        self.deferred = hints;
        can
    }

    /// Their look is over, and it leaves the publication as it is. A look that
    /// somebody disturbed keeps them, and says nothing.
    pub(super) fn hints_told_nothing(&self) -> bool {
        self.state == State::Ready && self.pass.as_ref().is_some_and(|p| p.preserve_index)
    }

    /// A pytest run had the environment that is published.
    fn selected(&self, f: &Flight) -> bool {
        !matches!(self.hosts[f.part], Host::Pytest(_))
            || f.selection.as_ref() == self.inventory.selection(&f.files[0].project)
    }

    /// The look that judged another run began after this one had ended too,
    /// and nothing has moved since. Such a run comes first.
    pub(super) fn is_proven(&mut self) -> bool {
        if !self.settled_inventory() {
            return false;
        }
        let Some(n) = self.flights.iter().position(|f| self.proves(f)) else {
            return false;
        };
        self.flights[..=n].rotate_right(1);
        true
    }

    pub(super) fn proves(&self, f: &Flight) -> bool {
        !f.active() && !f.aside && f.proven == Some((self.ledger.epoch(), self.withdrawals))
    }

    /// The question to the producers and the look at the files came after the
    /// end of these runs too, so they need none of their own (032-1034).
    fn prove_others(&mut self) {
        let whole = self.can_confirm_refresh();
        let asked = |f: &Flight| whole || self.proving.as_ref().is_some_and(|p| p.is_for(f));
        let others = self.flights.iter().skip(1).map(|f| {
            !f.active()
                && f.barred.is_empty()
                && f.by_run.is_empty()
                && asked(f)
                && self.stood(f)
                && self.selected(f)
        });
        let others: Vec<_> = others.collect();
        let now = Some((self.ledger.epoch(), self.withdrawals));
        for (f, proven) in self.flights.iter_mut().skip(1).zip(others) {
            f.proven = now.filter(|_| proven);
        }
    }

    /// False: the producers have not answered yet.
    pub(super) fn verify_tier(&mut self, at: i64) -> io::Result<bool> {
        if !self.can_verify_tier() {
            self.reconcile_for_run();
            self.relist_run();
            return Ok(true);
        }
        self.gather.begins();
        let installs = self.installs(None);
        let folders = (installs.as_ref()).is_ok_and(|now| self.only_folders_moved(now).is_some());
        self.learn()?;
        if self.state != State::Ready {
            return Ok(true);
        }
        if !self.can_confirm_refresh() {
            let sequence = self.flights[0].sequence;
            match self.producers_stand(sequence)? {
                None => return Ok(false),
                Some(true) => (),
                // Only a new listing can say what moved.
                Some(false) => {
                    self.reconcile();
                    self.relist_run();
                    return Ok(true);
                }
            }
        }
        // One look after the environment and executable probes closes the disk
        // window for both. An edit that it finds goes first: it can be what
        // moved the environment.
        let moved = if folders {
            Ok(false)
        } else {
            installs.map(|now| self.settings_moved() || !now.stand)
        };
        let stands = moved.map(|moved| !moved && self.check_project_nodes());
        self.gather.looks += 1;
        let check = match self.full_pass(at) {
            Err(e) if self.looks_again(&e) => return Ok(true),
            check => check?,
        };
        let edited = self.pass_moved(&check);
        if !edited && !stands? {
            self.withdraw_producers();
            return Ok(true);
        }
        if edited || check.withdraws(&self.ledger) {
            self.pass = Some(check);
            return self.submit().map(|()| true);
        }
        if !folders {
            self.prove_others();
        }
        self.finish_after(at, true)?;
        if folders {
            self.relist_for_folders();
        }
        Ok(true)
    }

    /// A writer ack may have taken arbitrarily long. Do not spend the discovery
    /// fence twice. Recheck even directory-only and non-git install inputs here.
    pub(super) fn complete(&mut self, at: i64) -> io::Result<()> {
        self.gather.looks += 1;
        if self.completion_moved(at)? {
            return Ok(());
        }
        let config = self.config.reload(&self.reg)?;
        if !self.config.same_settings(&config) {
            self.invalidate_hosts();
            return Ok(());
        }
        let stand = self.names_stand();
        self.listing.set_names_stand(stand);
        let keyed = self.stands_keyed();
        self.listing.set_names_stand(false);
        let (again, users) = if keyed {
            (None, None)
        } else {
            let Some((index, users)) = self.key_again()? else {
                return Ok(());
            };
            (Some(index), users)
        };
        if !self.check_project_nodes() {
            return Ok(());
        }
        if let Some(index) = again {
            self.inventory.index = Some(index);
        }
        self.inventory.admissions = std::mem::take(&mut self.scan.admissions);
        self.release_scan();
        // A native producer was asked once more, for the part of this run
        // (`producer_ready`). It attests every run that had its selection.
        let part = self.flights[0].part;
        let attested = |f: &Flight| match self.hosts.get(f.part) {
            Some(Host::Pytest(_) | Host::Container(_)) => {
                f.part == part
                    && f.selection.as_ref() == self.inventory.selection(&f.files[0].project)
            }
            _ => true,
        };
        let proven = |f: &Flight| f.covered && users.is_none() && attested(f);
        let proven: Vec<_> = self.flights.iter().map(proven).collect();
        let now = Some((self.ledger.epoch(), self.withdrawals));
        for (f, proven) in self.flights.iter_mut().zip(proven) {
            f.proven = now.filter(|_| proven);
        }
        self.finish(at)?;
        if users.is_some() {
            self.relist_for_folders();
        }
        Ok(())
    }

    /// The keys that were just saved are the ones that `key_again` would make.
    fn stands_keyed(&self) -> bool {
        let index = self.inventory.index.as_ref().unwrap();
        let observation = Observation {
            policy: &self.config.loaded.policy,
            producers: &self.scan.producers,
            environments: &self.scan.environments,
            closures: &self.scan.closures,
        };
        self.settled_inventory()
            && !self.scan.asked_again
            && !self.tentative_inventory()
            && self.hosts.iter().all(|h| h.omitted().is_some())
            && (self.flights.iter())
                .filter(|f| !f.active())
                .all(|f| f.others.values().all(|o| o.key.is_some()))
            && self
                .inventory
                .files(&self.ledger)
                .all(|(id, f)| self.scan.incomplete.get(&f) == self.inventory.gap(id))
            && matches!(
                (self.keying).stands(index, &self.ledger, &self.listing, &observation),
                Ok(true)
            )
    }

    /// None when an input moved, and the run is judged again. With the files
    /// that `only_folders_moved` refuses.
    fn key_again(&mut self) -> io::Result<Option<(Index, Option<HashSet<FileId>>)>> {
        let Some(index) = self.refresh()? else {
            self.state = State::Dirty;
            self.watch.request_reconcile();
            return Ok(None);
        };
        let users = (self.installs(None).ok()).and_then(|now| self.only_folders_moved(&now));
        let old = self.inventory.index.as_ref().unwrap();
        if index.rows().len() != old.rows().len()
            || index.projects.iter().any(|(name, project)| {
                old.projects.get(name).is_none_or(|p| {
                    users.is_none() && p.installed != project.installed
                        || p.environment != project.environment
                })
            })
            || self.inventory.files(&self.ledger).any(|(id, f)| {
                self.scan.incomplete.get(&f) != self.inventory.gap(id)
                    || users.as_ref().is_none_or(|users| !users.contains(&id))
                        && (index.get(&self.ledger, &f))
                            .zip(old.get(&self.ledger, &f))
                            .is_none_or(|(k, old)| k.key != old.key || k.outside != old.outside)
            })
        {
            self.invalidate_hosts();
            return Ok(None);
        }
        Ok(Some((index, users)))
    }
}
