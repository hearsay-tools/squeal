use super::*;

impl WorktreeEngine {
    pub(in crate::assembly) fn poll_run(
        &mut self,
        event: &mut impl FnMut(squeal_wire::Event),
    ) -> io::Result<()> {
        for f in self
            .flight
            .iter_mut()
            .chain(&mut self.sibling)
            .filter(|f| f.active())
        {
            let advanced = match f.owned.as_mut().map(|h| h.drain(&mut self.events, event)) {
                Some(Ok(true)) => continue,
                Some(Err(e)) => Err(e),
                _ => f.advance(self.now, &mut self.hosts, self.reg.close_timeout),
            };
            match advanced {
                Ok(false) => continue,
                Ok(true) if f.routed => {
                    f.machines = remote::provenance(
                        f.report.as_mut().unwrap(),
                        &self.remote.inputs.lock().unwrap(),
                        &f.run,
                        &mut f.others,
                    )?;
                    self.outcomes.proven_placement(f.sequence, &f.machines);
                }
                Ok(true) => (),
                Err(e) if f.owned.is_some() => {
                    self.last_loss = Some(format!("{}: {e}", f.run));
                    f.lost(&self.hosts);
                }
                Err(e) => return Err(e),
            }
            self.state = State::Dirty;
            self.watch.request_reconcile();
        }
        // Only a terminal flight can own a staged write. Never rotate one
        // out when the other worker answers during discovery or writer retry.
        if self.flight.as_ref().is_some_and(Flight::active)
            && self.sibling.as_ref().is_some_and(|f| !f.active())
        {
            std::mem::swap(&mut self.flight, &mut self.sibling);
        }
        Ok(())
    }
}

impl Flight {
    fn advance(&mut self, now: u64, hosts: &mut [Host], budget: Duration) -> io::Result<bool> {
        if self.poll(now, hosts)? {
            return Ok(true);
        }
        if self.tier.deadline.is_some_and(|d| d <= now) {
            self.cancel(hosts, now, budget, true)?;
        }
        Ok(false)
    }
}
