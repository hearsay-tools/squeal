//! Park the prepared host call in its original flight until the clone
//! writer has published the selected keys. No SQL or waits in the engine.
use super::*;
use squeal_wire::HostRunner;

impl WorktreeEngine {
    /// Only the live journal opts in. Keep polling watches and the other
    /// flight while the selected keys wait for their writer acknowledgement.
    pub fn require_claims(&mut self) {
        self.claim_before_send = true;
    }

    pub fn pending_claim(&self) -> Option<(u64, HashMap<TestFileRef, String>)> {
        let f = self
            .flight
            .iter()
            .chain(&self.sibling)
            .find(|f| f.unsent.is_some())?;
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
            Some((file, work.key.as_str()))
        })
    }

    /// Reconcile a replacement inventory only with the original selected keys.
    pub fn live_claims(&self) -> impl Iterator<Item = (&TestFileRef, &str)> {
        self.flight
            .iter()
            .chain(&self.sibling)
            .filter(|f| self.claim_before_send && !f.bar_all && !f.lost_or_not_started())
            .flat_map(|f| self.claims(f))
    }

    /// An owner loss or cancellation while the writer was busy cannot send
    /// a delayed request, nor may an old acknowledgement release a new tier.
    pub fn send_prepared(&mut self, sequence: u64, claimed: bool) -> io::Result<()> {
        let Some(f) = self
            .flight
            .iter_mut()
            .chain(&mut self.sibling)
            .find(|f| f.sequence == sequence)
        else {
            return Ok(());
        };
        let Some((options, budget)) = f.unsent.take() else {
            return Ok(());
        };
        let beside = f.beside;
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
        let reports = match &self.config.hosts[f.part] {
            Spec::Js(HostRunner::NodeTest, _) | Spec::Process(_) => false,
            Spec::Js(..) => self.config.policy["observe"] == Value::Bool(true),
            Spec::Pytest(_) | Spec::Container(..) => true,
        };
        if reports && !f.routed {
            f.launch = self.listing.launch();
        }
        let call = f
            .owned
            .as_mut()
            .unwrap_or_else(|| &mut self.hosts[f.part])
            .run(&f.files, options, budget);
        if beside && let Some(h) = &self.remote.handoff {
            h.beside(&f.tier);
        }
        f.not_started = call.is_err();
        match call {
            Ok(call) => f.call = Some(call),
            Err(e) if f.paired_batch => {
                // Registration already owns this turn and its charge. Stage
                // NotStarted first; only its exact ack can release either.
                self.front_failed(sequence);
                let run = &self.flight.as_ref().unwrap().run;
                self.last_loss = Some(format!("{run}: run launch: {e}"));
                self.reconcile();
                if !beside {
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
        if self
            .sibling
            .as_ref()
            .is_some_and(|s| s.sequence == sequence)
        {
            std::mem::swap(&mut self.flight, &mut self.sibling);
        }
    }
}
