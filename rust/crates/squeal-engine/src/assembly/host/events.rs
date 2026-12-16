use super::*;
use squeal_wire::Event;

impl WorktreeEngine {
    /// Return true when the event budget was consumed. Drain before using HostValues.
    pub(in crate::assembly) fn drain(&mut self, sink: &mut impl FnMut(Event)) -> io::Result<bool> {
        for (part, host) in self.hosts.iter_mut().enumerate() {
            let flight = self
                .flight
                .as_ref()
                .filter(|f| f.part == part && f.owned.is_none());
            if host.drain(&mut self.events, &mut |event| {
                if let Event::FileEnded { run, test_file } = &event
                    && let Some(f) = flight
                    && f.call.as_ref().is_some_and(|p| p.id() == Some(*run))
                    && let Some(file) = TestFileRef::from_json(test_file)
                    && let Some(id) = self.inventory.id(&self.ledger, &file)
                {
                    self.scheduler.file_ended(f.tier.id, id);
                }
                sink(event);
            })? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl Host {
    /// A pass has its own protocol ids. Never forward a beforeForce
    /// acknowledgement to the discovery session, even on the same lane.
    pub(in crate::assembly) fn drain(
        &mut self,
        events: &mut u64,
        sink: &mut impl FnMut(Event),
    ) -> io::Result<bool> {
        for i in 0..64 {
            let Some(event) = (match self {
                Host::Js(h) => h.try_event(),
                Host::Routed(r) => r.events.try_recv().ok(),
                _ => None,
            }) else {
                break;
            };
            *events = events.saturating_add(1);
            if let (Host::Js(h), Event::BeforeForce { run, .. }) = (&mut *self, &event) {
                let id = *run;
                sink(event);
                h.forced(id).map_err(io::Error::other)?;
            } else {
                sink(event);
            }
            if i == 63 {
                return Ok(true);
            }
        }
        if let Host::Js(h) = self
            && let Some(e) = h.lost()
        {
            return Err(io::Error::other(e.clone()));
        }
        Ok(false)
    }
}
