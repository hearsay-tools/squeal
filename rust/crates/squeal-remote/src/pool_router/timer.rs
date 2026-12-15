use super::*;
impl<R: PoolRemote> Core<R> {
    // One look at a time. Exit wakes the receiver and joins this worker, so
    // neither a late beat nor a timer walk can outlive slot release.
    pub(super) fn run(self: Arc<Self>, rx: mpsc::Receiver<Wake>) {
        let mut watch = LeaseWatch::new(self.o.room.clone());
        let mut beat = Instant::now();
        let mut check = Instant::now();
        loop {
            let (waiting, slot) = {
                let s = self.state.lock().unwrap();
                (s.waiting, s.slot.clone())
            };
            let retry = waiting || slot.as_ref().is_some_and(|s| s.waiting());
            let mut wait = Duration::from_secs(86400);
            if !self.ended() {
                if slot.is_some() {
                    wait = wait.min(self.o.heartbeat.saturating_sub(beat.elapsed()))
                }
                if retry {
                    wait = wait.min(self.o.lease_retry.saturating_sub(check.elapsed()))
                }
            }
            match rx.recv_timeout(wait) {
                Ok(Wake::Exit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(Wake::Retry) => check = Instant::now(),
                Ok(Wake::Walk) => {
                    self.walk(&mut watch);
                    beat = Instant::now();
                    check = beat;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if self.ended() {
                        continue;
                    }
                    if let Some(slot) = &slot
                        && beat.elapsed() >= self.o.heartbeat
                    {
                        if let Err(e) = slot.beat() {
                            (self.o.log)(&format!("pool {}: slot not renewed: {e}", slot.name))
                        }
                        beat = Instant::now();
                    }
                    if !retry || check.elapsed() < self.o.lease_retry {
                        continue;
                    }
                    let resumed = if let Some(slot) = slot {
                        slot.retry().unwrap_or_else(|e| {
                            (self.o.log)(&format!("waiting for a lease: {e}"));
                            false
                        })
                    } else if watch.room() && self.start() {
                        self.walk(&mut watch);
                        self.state.lock().unwrap().bound
                    } else {
                        false
                    };
                    if resumed && !self.ended() {
                        (self.o.on_bound)()
                    }
                    check = Instant::now();
                }
            }
        }
        self.unbind();
        self.state.lock().unwrap().walking = false;
        self.settled.notify_all();
    }
}
