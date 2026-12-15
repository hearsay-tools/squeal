use super::*;
impl Owner<'_> {
    pub fn event(&mut self, event: ShareEvent) {
        if self.ended() {
            return;
        }
        match event {
            ShareEvent::Log(line) => self.log(line),
            ShareEvent::SlotLost => {
                let pool = self.o.pool.as_deref().unwrap_or_default();
                self.log(format!(
                    "pool {pool}: its slot was gone at a heartbeat; claimed again"
                ));
                if let Some(slot) = &self.o.slot {
                    match slot.claim(Some(&self.shared.exit)) {
                        Ok(false) if self.awake() => {
                            self.log(format!(
                                "pool {pool} is full; remote machine {} let go",
                                self.machine.as_ref().unwrap().id()
                            ));
                            if let Err(e) = self.sleep_all() {
                                self.log(e.to_string())
                            }
                        }
                        Err(e) => self.log(format!("pool {pool}: slot not claimed again: {e}")),
                        _ => {}
                    }
                }
            }
            ShareEvent::Lost(id) => {
                if self.lease.holds(&id) || !self.machine.as_ref().is_some_and(|m| id == m.id()) {
                    return;
                }
                self.log(format!(
                    "remote machine {id}: its lease was taken; the next run claims a machine again"
                ));
                self.publish(false);
                self.disk.wake();
                self.shared.loss.lock().unwrap().at = Some(self.incarnation);
                self.retry_loss();
            }
        }
    }
    // A close can wait for a lane. A successful reclaim meanwhile invalidates
    // this close before it touches the next lane or the new master.
    pub fn retry_loss(&self) {
        let mut loss = self.shared.loss.lock().unwrap();
        if !loss.pending() {
            return;
        }
        let at = loss.at.unwrap();
        if self.incarnation != at || self.awake() || self.ended() || self.machine.is_none() {
            loss.at = None;
            return;
        }
        loss.running = true;
        let shared = self.shared.clone();
        let target = self.target.clone();
        let o = self.o.clone();
        let id = self.machine.as_ref().unwrap().id().to_owned();
        let result = thread::Builder::new()
            .name("lease-loss".into())
            .spawn(move || {
                let stands = || {
                    !shared.exit.load(Ordering::Acquire)
                        && shared
                            .current
                            .lock()
                            .unwrap()
                            .as_ref()
                            .is_some_and(|m| !m.awake && m.incarnation == at)
                };
                let result = shared.close_lanes(stands, || {
                    owner::close(&o, &target, &id);
                    Ok(())
                });
                let mut loss = shared.loss.lock().unwrap();
                loss.running = false;
                if result == Ok(None) && loss.at == Some(at) {
                    loss.at = None
                }
                drop(loss);
                if let Err(e) = result {
                    (o.log)(&format!("remote machine {id}: channels not closed: {e}"))
                }
            });
        if let Err(e) = result {
            loss.running = false;
            self.log(e.to_string())
        }
    }
}
