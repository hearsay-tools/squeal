use super::*;
use squeal_wire::Event;
impl WorktreeEngine {
    /// Return true when the event budget was consumed. Drain before using HostValues.
    pub(in crate::assembly) fn drain(&mut self, sink: &mut impl FnMut(Event)) -> io::Result<bool> {
        for (part, h) in self.hosts.iter_mut().enumerate() {
            if let Host::Routed(r) = h {
                for i in 0..64 {
                    let Ok(ev) = r.events.try_recv() else { break };
                    self.events = self.events.saturating_add(1);
                    sink(ev);
                    if i == 63 {
                        return Ok(true);
                    }
                }
                continue;
            }
            let Host::Js(h) = h else { continue };
            for i in 0..64 {
                let Some(event) = h.try_event() else { break };
                self.events = self.events.saturating_add(1);
                match &event {
                    Event::BeforeForce { run, .. } => {
                        let id = *run;
                        sink(event);
                        h.forced(id).map_err(io::Error::other)?;
                    }
                    Event::FileEnded { run, test_file } => {
                        if let Some(f) = &self.flight
                            && f.part == part
                            && f.call.as_ref().is_some_and(|p| p.id() == Some(*run))
                            && let Some(file) = TestFileRef::from_json(test_file)
                            && let Some(id) = self.inventory.id(&self.ledger, &file)
                        {
                            self.scheduler.file_ended(f.tier.id, id);
                        }
                        sink(event);
                    }
                    _ => sink(event),
                }
                if i == 63 {
                    return Ok(true);
                }
            }
            if let Some(e) = h.lost() {
                return Err(io::Error::other(e.clone()));
            }
        }
        Ok(false)
    }
}
