//! The same map owns engine and history transitions. A closing slot excludes
//! lifecycle changes and joins, but never holds the mutex over a FIFO fence.
use super::*;

impl Registry {
    pub fn bindings(&self) -> Vec<Active> {
        self.roots
            .values()
            .filter_map(|s| match s {
                Slot::Active { engine, .. } => Some(Active::Engine(engine.clone())),
                Slot::History { binding, .. } => Some(Active::History(binding.clone())),
                _ => None,
            })
            .collect()
    }

    /// What a session of this root has to match. Not a use of it.
    pub(in crate::service) fn settings(&self, root: &Path) -> Option<Settings> {
        match self.roots.get(root.as_os_str()) {
            Some(Slot::Active { engine, .. }) => Some(engine.settings.clone()),
            Some(Slot::History { binding, .. }) => Some(binding.settings.clone()),
            _ => None,
        }
    }

    /// The History that this root holds now. Not a use of it.
    pub(in crate::service) fn inactive(&self, root: &Path) -> Option<Arc<Binding>> {
        match self.roots.get(root.as_os_str()) {
            Some(Slot::History { binding, .. }) => Some(binding.clone()),
            _ => None,
        }
    }

    pub(in crate::service) fn full(&self) -> bool {
        self.roots
            .values()
            .filter(|s| !s.history() || matches!(s, Slot::ClosingHistory { starting: true }))
            .count()
            >= ROOTS
    }

    pub(in crate::service) fn reserve_start(
        &mut self,
        root: &OsString,
        expected: Option<String>,
    ) -> Result<Option<Active>, Refusal> {
        if expected.is_some() {
            return Err(Refusal::NotRegistered);
        }
        if self.full() {
            return Err(Refusal::Full);
        }
        self.empty_since = None;
        if let Some(Slot::History { binding, .. }) = self.roots.get(root) {
            binding.book.retire();
            let old = binding.clone();
            self.roots
                .insert(root.clone(), Slot::ClosingHistory { starting: true });
            Ok(Some(Active::History(old)))
        } else {
            self.roots.insert(root.clone(), Slot::Starting);
            Ok(None)
        }
    }

    pub(in crate::service) fn history(
        &mut self,
        settings: &Settings,
        epoch: Option<&str>,
        new: impl FnOnce() -> Binding,
        end: Instant,
    ) -> Result<Arc<Binding>, Refusal> {
        self.accepting(end)?;
        if self.changing {
            return Err(Refusal::Busy);
        }
        let root = settings.root.as_os_str();
        match self.roots.get_mut(root) {
            Some(Slot::History { binding, used }) => {
                if binding.settings != *settings || epoch.is_some_and(|id| id != binding.epoch()) {
                    return Err(Refusal::Conflict);
                }
                *used = Instant::now();
                Ok(binding.clone())
            }
            Some(Slot::Active { .. }) => {
                #[cfg(test)]
                crate::service::faults::peer_clock::active_engine();
                Err(Refusal::Conflict)
            }
            Some(_) => Err(Refusal::Busy),
            None if epoch.is_some() => Err(Refusal::Conflict),
            None => {
                if self.roots.values().filter(|slot| slot.history()).count() >= ROOTS {
                    return Err(Refusal::Busy);
                }
                let binding = Arc::new(new());
                self.empty_since = None;
                self.roots.insert(
                    root.to_owned(),
                    Slot::History {
                        binding: binding.clone(),
                        used: Instant::now(),
                    },
                );
                Ok(binding)
            }
        }
    }

    /// 032 D16: an intent creates only if absent, and only from the exact
    /// History binding its own Preflight held. Any other slot (a normal
    /// registration, a successor binding, a transition) is not its to start
    /// or retire: `None`, and nothing changes.
    pub(in crate::service) fn reserve_intent(
        &mut self,
        binding: &Arc<Binding>,
        end: Instant,
    ) -> Result<Option<Arc<Binding>>, Refusal> {
        self.accepting(end)?;
        if self.changing {
            return Err(Refusal::Busy);
        }
        let root = binding.settings.root.as_os_str().to_owned();
        match self.roots.get(&root) {
            Some(Slot::History { binding: held, .. }) if Arc::ptr_eq(held, binding) => (),
            _ => return Ok(None),
        }
        match self.reserve_start(&root, None)? {
            Some(Active::History(old)) => Ok(Some(old)),
            _ => Err(Refusal::Failed),
        }
    }

    /// Give back an intent's own `Starting` reservation before any engine.
    pub(in crate::service) fn release_starting(&mut self, root: &OsString) {
        if matches!(self.roots.get(root), Some(Slot::Starting)) {
            self.roots.remove(root);
        }
    }

    pub(in crate::service) fn check_history(
        &self,
        expected: &Binding,
        end: Instant,
    ) -> Result<(), Refusal> {
        self.accepting(end)?;
        match self.roots.get(expected.settings.root.as_os_str()) {
            Some(Slot::History { binding, .. }) if std::ptr::eq(expected, binding.as_ref()) => {
                Ok(())
            }
            _ => Err(Refusal::Conflict),
        }
    }

    /// 032-384: an admitted pinned Open is a use of its exact History
    /// binding. Only under the caller's own lifecycle reservation, which
    /// keeps the reaper and every transition out; never mints or moves a slot.
    pub(in crate::service) fn use_history(&mut self, expected: &Binding) -> Result<(), Refusal> {
        if !self.changing {
            return Err(Refusal::Invalid);
        }
        match self.roots.get_mut(expected.settings.root.as_os_str()) {
            Some(Slot::History { binding, used }) if std::ptr::eq(expected, binding.as_ref()) => {
                *used = Instant::now();
                Ok(())
            }
            _ => Err(Refusal::Conflict),
        }
    }

    fn take_idle(&mut self, now: Instant) -> Vec<(OsString, Arc<Binding>)> {
        if self.changing {
            return vec![];
        }
        let mut closing = vec![];
        for (root, slot) in &mut self.roots {
            if let Slot::History { binding, used } = slot
                && (self.stopping || now.saturating_duration_since(*used) >= EMPTY)
            {
                binding.book.retire();
                closing.push((root.clone(), binding.clone()));
                *slot = Slot::ClosingHistory { starting: false };
            }
        }
        closing
    }
}

impl Service {
    /// Joins the root's History, or mints it with `nonce`. A session with
    /// another environment joins it as it joins an engine (032-986). That reads
    /// the policy, so never under the registry lock, and it comes after the
    /// refusal: another terminal can mint while this one looks.
    pub(in crate::service) fn join_history(
        &self,
        settings: &Settings,
        epoch: Option<&str>,
        nonce: &str,
        end: Instant,
    ) -> Result<Arc<Binding>, Refusal> {
        let join = |s: &Settings| {
            let new = || Binding::new(self, s.clone(), nonce.to_owned());
            self.registry.lock().unwrap().history(s, epoch, new, end)
        };
        match join(settings) {
            Err(Refusal::Conflict) => join(&self.hook_inputs(settings.clone(), None, end)?),
            reply => reply,
        }
    }

    /// A start retires the book of the resting root, and with it each report
    /// that a hook printed and has not voted on: the engine then tells it a
    /// second time (032-996). So `reserve` waits a moment for those votes. The
    /// vote of a killed hook does not come.
    pub(in crate::service) fn after_votes<T>(
        &self,
        root: &OsString,
        end: Instant,
        mut reserve: impl FnMut(&mut Registry) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        const VOTES: Duration = Duration::from_millis(500);
        let by = end.min(Instant::now() + VOTES);
        loop {
            let mut r = self.registry.lock().unwrap();
            let owed = matches!(r.roots.get(root), Some(Slot::History { binding, .. }) if binding.book.owed());
            if !owed || Instant::now() >= by {
                match reserve(&mut r) {
                    Err(Refusal::Full) if Instant::now() + Duration::from_millis(10) < by => {
                        r.make_room();
                    }
                    done => return done,
                }
            }
            drop(r);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub(super) fn reap_history(&self, now: Instant) {
        let closing = self.registry.lock().unwrap().take_idle(now);
        for (root, h) in closing {
            // A failed idle fence is counted and quarantined under the map lock.
            let _ = self.close_history(&root, h, None);
        }
    }
    pub(in crate::service) fn close_history(
        &self,
        root: &OsString,
        h: Arc<Binding>,
        start: Option<Instant>,
    ) -> Result<(), Refusal> {
        let fenced = h.book.fence();
        let mut r = self.registry.lock().unwrap();
        if let Err(error) = fenced {
            if start.is_none() {
                r.cleanup.history_fence(&error);
            }
            r.roots.insert(root.clone(), Slot::QuarantinedHistory(h));
            r.fail();
            return Err(Refusal::Unavailable);
        }
        r.roots.remove(root);
        match start {
            Some(end) => {
                r.accepting(end)?;
                r.roots.insert(root.clone(), Slot::Starting);
            }
            // 011 C9, 032 D15 (decision 20370): one idle period. Only the
            // reaper closes with no start, and only after `EMPTY` from the
            // last use (or at shutdown). When that empties the map, exit now,
            // under the lock that admits, instead of a second `EMPTY` in
            // `candidates`. Any other slot (a sibling, a start, a drain)
            // keeps the clone. A startup intent can precede its slot (032-369).
            None if r.roots.is_empty() && r.intents.is_empty() && !r.changing => r.stop(),
            None => (),
        }
        Ok(())
    }
}
