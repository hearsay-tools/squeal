use super::*;
use host::worker::Asked;
impl WorktreeEngine {
    /// A slow inventory write can outlive a venv, image or consent. Refresh
    /// just that producer before the final key comparison. Run this ahead of
    /// the disk fence, so a change during the probe cannot evade that fence.
    pub(in crate::assembly) fn producer_ready(&mut self) -> io::Result<bool> {
        let f = self.flights.first().unwrap();
        if f.bar_all {
            return Ok(true);
        }
        let Some(Host::Pytest(worker) | Host::Container(worker)) = self.hosts.get(f.part) else {
            return Ok(true);
        };
        let Some(proof) = &self.scan.proof else {
            let asked = Asked {
                changes: Some(self.withdrawals),
                edits: self.invalidations.clone(),
            };
            self.scan.proof = Some(
                worker
                    .discover(self.reg.call_timeout, asked)
                    .map_err(io::Error::other)?,
            );
            return Ok(false);
        };
        let Some(reply) = proof.try_take() else {
            return Ok(false);
        };
        self.scan.proof = None;
        let reply = reply.map_err(io::Error::other)?;
        self.remarks.extend(reply.remark);
        let project = &reply.environment.runner.project;
        if self.scan.parts.get(project) != Some(&slot(f.part)?) {
            return Err(io::Error::other(
                "producer changed project during completion",
            ));
        }
        // Unlike a local JS session each of these workers owns exactly one project.
        let index = self
            .scan
            .producers
            .iter()
            .position(|(name, _)| name == project)
            .unwrap();
        let admission = reply
            .admission
            .ok_or_else(|| io::Error::other("missing completion proof"))?;
        // Rechecking a newer selection must not attest the previous run or
        // replace the published proof at an otherwise identical key.
        if admission.local_selection() != self.inventory.selection(project)
            || admission.local_selection() != f.selection.as_ref()
        {
            self.invalidate_hosts();
            return Ok(false);
        }
        self.scan.asked_again = true;
        self.scan.admissions.insert(project.clone(), admission);
        self.scan.producers[index].1 = reply.producer;
        self.scan
            .closures
            .retain(|c| &c.test_file.project != project);
        self.scan.incomplete.retain(|f, _| &f.project != project);
        self.scan.incomplete.extend(reply.incomplete);
        self.scan.closures.extend(reply.closures);
        self.scan.environments[index] = reply.environment;
        Ok(true)
    }
}
