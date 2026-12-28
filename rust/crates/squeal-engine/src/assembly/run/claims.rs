//! Park the prepared host call in its original flight until the clone
//! writer has published the selected keys. No SQL or waits in the engine.
use super::*;
use host::facts::StartupReads;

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
            if f.barred.contains(&id) {
                return None;
            }
            let work = self.scheduler.selected(f.tier.id, id)?;
            // The result it has stands while a second look runs (032-904).
            (!work.second).then_some((file, work.key.as_str()))
        })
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
