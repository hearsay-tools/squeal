use super::*;
impl Lane {
    fn occupied(&self, s: &State) -> Option<String> {
        let t = self.target();
        if s.runs > 0 {
            Some(format!("a run is on remote {t}"))
        } else if s.plans > 0 {
            Some(format!("a planning call is on remote {t}"))
        } else if s.connecting {
            Some(format!("remote {t} is connecting"))
        } else if s.sleeping {
            Some(format!("remote {t} is going to sleep"))
        } else {
            None
        }
    }
    pub fn close(&self) -> Result<()> {
        self.shutdown(true)
    }
    pub(crate) fn shutdown(&self, local: bool) -> Result<()> {
        let before = std::time::Instant::now();
        if self.closed.swap(true, Release) {
            return Ok(());
        }
        let mut s = self.state.lock().unwrap();
        let idle = local && s.session.is_some() && self.occupied(&s).is_none();
        let host = s.session.take().or_else(|| s.comparing.take());
        s.report = LaneReport::new(LaneState::NotConnected);
        drop(s);
        let result = host.map_or(Ok(()), |mut h| {
            // Only the last owner of an idle, published session can retire
            // an earlier exit. Never reinterpret a shared or cached close.
            if idle
                && let Some(session) = Arc::get_mut(&mut h)
                && session.closed.get().is_none()
            {
                session.host.retire(before)
            } else {
                h.close()
            }
        });
        let s = self.state.lock().unwrap();
        drop(
            self.changed
                .wait_while(s, |s| s.connecting || s.runs + s.plans > 0 || s.sleeping)
                .unwrap(),
        );
        if local {
            self.o.here.close()?;
        }
        result
    }
}
impl SharedLane for Lane {
    fn busy(&self) -> Option<String> {
        self.occupied(&self.state.lock().unwrap())
    }
    fn sleep(&self, next: &mut dyn FnMut() -> Result<Option<String>>) -> Result<Option<String>> {
        let mut s = self.state.lock().unwrap();
        if let Some(busy) = self.occupied(&s) {
            return Ok(Some(busy));
        }
        if self.closed.load(Acquire) {
            drop(s);
            return next();
        }
        s.sleeping = true;
        s.report = LaneReport::new(LaneState::Asleep);
        s.failures = 0;
        s.retry = 0;
        let host = s.session.take();
        // Local planning still keys against the last verified machine while asleep.
        if let Some(h) = &host {
            s.sleeping_core = h.core.lock().unwrap().take();
        }
        drop(s);
        if let Some(h) = host
            && let Err(e) = h.close()
        {
            (self.o.log)(&format!("remote host close: {e}"));
        }
        let outcome = next();
        self.state.lock().unwrap().sleeping = false;
        self.changed.notify_all();
        self.status(&format!(
            "asleep; the next {} run wakes it",
            tiers_text(&self.o.config.lanes)
        ));
        outcome
    }
}
pub(super) struct Activity<'a> {
    lane: &'a Lane,
    run: bool,
    touch: bool,
}
impl Drop for Activity<'_> {
    fn drop(&mut self) {
        let mut s = self.lane.state.lock().unwrap();
        if self.run {
            s.runs -= 1
        } else {
            s.plans -= 1
        }
        drop(s);
        self.lane.changed.notify_all();
        if self.touch {
            self.lane.touch(self.run)
        }
    }
}
impl Lane {
    pub(super) fn begin(&self, run: bool) -> Activity<'_> {
        self.activity(run, None)
    }
    pub(super) fn activity(
        &self,
        run: bool,
        retry: Option<&crate::machine_share::ListingRetry>,
    ) -> Activity<'_> {
        let mut s = self.state.lock().unwrap();
        if run {
            s.runs += 1
        } else {
            s.plans += 1
        }
        drop(s);
        let touch = retry.is_none();
        if touch {
            self.touch(run);
        }
        Activity {
            lane: self,
            run,
            touch,
        }
    }
}
