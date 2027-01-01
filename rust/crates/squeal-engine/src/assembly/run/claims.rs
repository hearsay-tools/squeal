//! Park the prepared host call in its original flight until the clone
//! writer has published the selected keys. No SQL or waits in the engine.
use super::*;
use host::facts::StartupReads;
use squeal_scheduler::Peer;

impl WorktreeEngine {
    /// Only the live journal opts in. Keep polling watches and the other
    /// flight while the selected keys wait for their writer acknowledgement.
    pub fn require_claims(&mut self) {
        self.claim_before_send = true;
    }

    pub fn pending_claim(&self) -> Option<(u64, HashMap<TestFileRef, String>)> {
        let f = self.flights.iter().find(|f| f.unsent.is_some())?;
        Some((
            f.sequence,
            self.claims(f)
                .map(|(file, key)| (file.clone(), key.to_owned()))
                .collect(),
        ))
    }

    fn claims<'a>(&'a self, f: &'a Flight) -> impl Iterator<Item = (&'a TestFileRef, &'a str)> {
        f.tier.files.iter().zip(&f.files).filter_map(|(&id, file)| {
            if f.moved_key(id) {
                return None;
            }
            let work = self.scheduler.selected(f.tier.id, id)?;
            // The result it has stands while a second look runs (032-904).
            (!work.second).then_some((file, work.key.as_str()))
        })
    }

    /// A cheap store probe is worthwhile only where a full lookup could
    /// stand for a run. Reuse itself still belongs solely to `peer_results`.
    pub fn share_claim(&self, file: &TestFileRef, key: &str) -> Option<(bool, Option<String>)> {
        let id = self.inventory.id(&self.ledger, file)?;
        let (wait, checked) = self.scheduler.share(id, key, self.now)?;
        let index = self.inventory.index.as_ref()?;
        let row = index.get(&self.ledger, file)?;
        let part = self.inventory.part(id);
        (self.remote.lookup.results.is_some()
            && !key.is_empty()
            && row.key == key
            && self.may_lookup(file, key)
            && !self.tentative_inventory()
            && self.inventory.saving(id, row, false).keeps_key()
            && self.inventory.gap(id).is_none()
            && self.hosts.get(part).is_some()
            && self.stands_at(index, part, &file.project, row)
            && (!self.config.hosts[part].at().missing_imports_block_reuse()
                || row.imports.is_some()))
        .then(|| (wait, checked.map(str::to_owned)))
    }

    /// Nothing was published: put the whole tier back before the next plan.
    /// Only the refused keys wait. Re-picking fills their places without
    /// mutating a host selection, its estimate or its remote entitlement.
    pub fn repick(
        &mut self,
        sequence: u64,
        held: Vec<(TestFileRef, String, Peer)>,
    ) -> io::Result<()> {
        let Some(n) = self
            .flights
            .iter()
            .position(|f| f.sequence == sequence && f.unsent.is_some())
        else {
            return Ok(());
        };
        let mut f = self.flights.remove(n);
        self.outcomes.unstart(&self.ledger, sequence);
        let group = self.scheduler.keeps_process(f.tier.id);
        self.scheduler.finish(f.tier.id, Finish::NotStarted, []);
        self.planner_wake = None;
        if f.routed {
            if let Some(Host::Routed(host)) = f.owned.as_ref().or_else(|| self.hosts.get(f.part)) {
                host.retire(&f.run);
            }
            self.remote.inputs.lock().unwrap().release(&f.run);
        }
        self.leave_pass(&mut f, group, true)?;
        self.close_folders(&mut f);
        self.release_logs(f.logs)?;
        for (file, key, run) in held {
            let Some(id) = self.inventory.id(&self.ledger, &file) else {
                continue;
            };
            let found = matches!(run, Peer::Stored(_));
            if self.scheduler.wait_on_peer(self.now, id, &key, Some(run)) && found {
                self.ask_lookup(self.now, &file, &key);
            }
        }
        Ok(())
    }

    /// Until the writer acknowledges its end, the tier still owns its keys.
    pub fn owns_claim(&self, sequence: u64) -> bool {
        self.flights
            .iter()
            .any(|f| f.sequence == sequence && !f.bar_all && !f.lost_or_not_started())
    }

    /// A native owner published a batch. Do not spend one admission per
    /// collision. A hint can only delay a queued key, never satisfy it.
    pub fn claims_elsewhere(
        &mut self,
        now: u64,
        owner: &str,
        keys: &[(TestFileRef, String)],
        started: bool,
    ) {
        for (file, key) in keys {
            let Some(id) = self.inventory.id(&self.ledger, file) else {
                continue;
            };
            if started {
                if self.share_claim(file, key).is_some_and(|(wait, _)| wait) {
                    self.scheduler.wait_on_peer(
                        now,
                        id,
                        key,
                        Some(Peer::Running(owner.to_owned())),
                    );
                }
            } else if self.scheduler.release_peer(id, key, owner) {
                self.planner_wake = None;
            }
        }
    }

    /// Reconcile a replacement inventory only with the original selected keys.
    pub fn live_claims(&self) -> impl Iterator<Item = (&TestFileRef, &str)> {
        self.flights
            .iter()
            .filter(|f| self.claim_before_send && !f.bar_all && !f.lost_or_not_started())
            .flat_map(|f| self.claims(f))
    }

    /// An owner loss or cancellation while the writer was busy cannot send
    /// a delayed request, nor may an old acknowledgement release a new tier.
    pub fn send_prepared(&mut self, sequence: u64, claimed: bool) -> io::Result<()> {
        let Some(f) = self.flights.iter_mut().find(|f| f.sequence == sequence) else {
            return Ok(());
        };
        let Some((options, budget)) = f.unsent.take() else {
            return Ok(());
        };
        let (part, owned) = (f.part, f.owned.is_some());
        if !claimed
            || self.gate.moved()
            || f.bar_all
            || !f.barred.is_empty()
            || f.withdrawals != self.withdrawals
            || f.tier.deadline.is_some_and(|at| at <= self.now)
        {
            f.not_started = true;
            self.front_failed(sequence);
            return Ok(());
        }
        // After the claim, so nothing can appear between this and the run. Its
        // transaction has ended: only this worktree's thread waits for the disk.
        let reports = match self.config.hosts[f.part].at().startup_reads() {
            StartupReads::Never => false,
            StartupReads::Observed => self.config.policy["observe"] == Value::Bool(true),
            StartupReads::Always => true,
        };
        if reports {
            f.launch = match f.routed {
                true => self.listing.launch_there(&self.ledger, f.epoch),
                false => self.listing.launch(&mut self.watch),
            };
            if let Some(launch) = f.launch.as_mut().filter(|_| !f.routed) {
                launch.stand(&self.ledger, self.outcomes.selected(sequence));
            }
        }
        let call = f
            .owned
            .as_mut()
            .unwrap_or_else(|| &mut self.hosts[f.part])
            .run(&f.files, options, budget);
        f.not_started = call.is_err();
        match call {
            Ok(call) => f.call = Some(call),
            Err(e) if self.flights.len() > 1 => {
                // Registration already owns this turn and its charge. Stage
                // NotStarted first; only its exact ack can release either.
                self.front_failed(sequence);
                let f = self.flights.iter().find(|f| f.sequence == sequence);
                let e = format!("{}: run launch: {e}", f.unwrap().run);
                self.last_loss = Some(e.clone());
                self.reconcile();
                if !owned && !self.lose_part(part, &e) {
                    // The failed warm send was on the listing session. It
                    // must not fail the next drain; the survivor owns its pass.
                    if let Err(e) = self.retire_hosts() {
                        self.last_loss = Some(format!("retiring launch: {e}"));
                    }
                }
            }
            Err(e) => return Err(io::Error::other(e)),
        }
        Ok(())
    }

    fn front_failed(&mut self, sequence: u64) {
        // The front owns a write until its ack. `drive` settles this one next.
        if self.outcomes.pending().is_none()
            && let Some(n) = self.flights.iter().position(|f| f.sequence == sequence)
        {
            self.flights[..=n].rotate_right(1);
        }
    }
}
