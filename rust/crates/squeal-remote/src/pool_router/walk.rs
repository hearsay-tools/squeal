use super::*;

#[derive(Default)]
struct Passes {
    passing: Vec<String>,
    waits: Vec<String>,
}
impl Passes {
    fn pass(&mut self, why: String, wait: String) {
        self.passing.push(why);
        self.waits.push(wait)
    }
    fn unavailable(&mut self, watch: &mut LeaseWatch, name: &str, why: &str, tried: bool) {
        watch.unavailable(name, tried.then_some(why));
        let why = format!("{name} {why}");
        self.pass(why.clone(), why);
    }
}
impl<R: PoolRemote> Core<R> {
    /// A pool that was really asked. The log keeps its reason, which the next walk's line replaces.
    fn failed(&self, passes: &mut Passes, watch: &mut LeaseWatch, name: &str, why: &str) {
        let why = masked::masked(why);
        (self.o.failed)(&format!("remote pool {name} {why}"));
        passes.unavailable(watch, name, &why, true);
    }
    pub(super) fn unbind(&self) {
        let (remote, slot) = {
            let mut s = self.state.lock().unwrap();
            s.bound = false;
            if let Some(bound) = s.remote_bound.take() {
                bound.store(false, Ordering::Release)
            }
            s.pool = None;
            (s.remote.take(), s.slot.take())
        };
        if let Some(slot) = &slot {
            slot.close()
        }
        let entries = self
            .state
            .lock()
            .unwrap()
            .entries
            .iter()
            .filter_map(Weak::upgrade)
            .collect::<Vec<_>>();
        for entry in entries {
            entry.discard()
        }
        if let Some(remote) = remote {
            remote.begin_exit();
            if let Err(e) = remote.release() {
                (self.o.log)(&format!("remote machine not released: {e}"))
            }
        }
        if let Some(slot) = slot {
            slot.release()
        }
    }
    /// Where a walk is. Its cut stays `Walking` until it binds or ends.
    fn tell(&self, state: StackState<'_>) {
        let line = self.line(state, &[]);
        self.state.lock().unwrap().line = line.clone();
        (self.o.say)(&line, REMOTE_SUMMARY_TOPIC);
    }
    pub(super) fn walk(self: &Arc<Self>, watch: &mut LeaseWatch) {
        watch.reset();
        self.walk_once(watch);
        let mut s = self.state.lock().unwrap();
        s.walking = false;
        self.settled.notify_all();
    }
    fn walk_once(self: &Arc<Self>, watch: &mut LeaseWatch) {
        let stack = &self.o.stack;
        let mut passes = Passes::default();
        let used = (self.o.used)();
        for pool in &stack.pools {
            if self.ended() {
                return;
            }
            let name = pool.name().unwrap_or_else(|| pool.provider());
            if let Some(lane) = pool.lane() {
                let skip = if !(self.o.allowed)() {
                    Some(format!("{name} forbidden (remote.allowed: false)"))
                } else {
                    used.iter()
                        .find(|r| !lane.runners.contains(r))
                        .map(|r| format!("{name} lacks {}", r.id()))
                };
                if let Some(why) = skip {
                    passes.pass(why.clone(), why);
                    continue;
                }
            }
            if let Some(why) = watch.resting(name) {
                let why = format!("{why}, tried less than a minute ago");
                passes.unavailable(watch, name, &why, false);
                continue;
            }
            let slot = RouterSlot::new(name, pool.max_leases(), self.o.clone(), self.wake.clone());
            self.state.lock().unwrap().slot = Some(slot.clone());
            match slot.claim(Some(&self.exiting)) {
                Err(e) => {
                    self.failed(&mut passes, watch, name, &format!("unavailable ({e})"));
                    self.unbind();
                    continue;
                }
                Ok(false) => {
                    let counts = slot.counts().unwrap();
                    passes.pass(format!("{name} full {counts}"), format!("{name} {counts}"));
                    watch.full(name, slot.cap());
                    self.unbind();
                    continue;
                }
                Ok(true) => {}
            }
            if self.ended() {
                self.unbind();
                return;
            }
            match pool {
                RemotePool::Local { .. } => {
                    self.bind(
                        Some(name),
                        StackState::Local {
                            pool: name,
                            lease: slot.lease_text().as_deref(),
                        },
                        &passes,
                        None,
                    );
                    return;
                }
                RemotePool::Remote(lane) => {
                    self.tell(StackState::Preparing { pool: name });
                    let bound = Arc::new(AtomicBool::new(false));
                    let context = self.context(lane, name, slot, bound.clone(), &passes);
                    let outcome = self.connect(context);
                    if !self.ended()
                        && matches!(outcome.state, LaneState::Ready | LaneState::Refused)
                    {
                        let line = outcome.reason.as_deref().unwrap_or(outcome.state.as_str());
                        self.bind(
                            Some(name),
                            StackState::Remote { pool: name, line },
                            &passes,
                            Some(bound),
                        );
                        return;
                    }
                    self.unbind();
                    if !self.ended() {
                        self.tell(StackState::Walking);
                    }
                    let why = outcome
                        .reason
                        .map_or_else(|| "unreachable".into(), |s| format!("unreachable ({s})"));
                    self.failed(&mut passes, watch, name, &why);
                }
            }
        }
        if self.ended() {
            return;
        }
        let forbidden = !(self.o.allowed)() && !stack.pools.iter().any(RemotePool::is_local);
        if forbidden || stack.when_full == WhenFull::Local {
            self.bind(None, StackState::Here { forbidden }, &passes, None);
            return;
        }
        let waiting = stack.when_full == WhenFull::Wait;
        let pools = passes.waits.iter().map(String::as_str).collect::<Vec<_>>();
        let state = if waiting {
            StackState::Waiting { pools: &pools }
        } else {
            StackState::None {
                when_full: stack.when_full,
            }
        };
        let line = self.line(state, &passes.passing);
        {
            let mut s = self.state.lock().unwrap();
            s.line = line.clone();
            s.waiting = waiting;
        }
        (self.o.say)("", REMOTE_POOL_TOPIC);
        (self.o.say)(&line, REMOTE_SUMMARY_TOPIC);
        (self.o.log)(&format!(
            "remote {}: no pool bound ({})",
            stack_label(stack),
            passes.passing.join("; ")
        ));
    }
    fn context(
        self: &Arc<Self>,
        lane: &LanePool,
        name: &str,
        slot: Arc<RouterSlot>,
        bound: Arc<AtomicBool>,
        passes: &Passes,
    ) -> PoolContext {
        let weak = Arc::downgrade(self);
        let name = name.to_owned();
        let passed = passes.passing.clone();
        let current = Arc::downgrade(&slot);
        PoolContext {
            lane: lane.clone(),
            slot,
            bound,
            exiting: self.exiting.clone(),
            summary: Arc::new(move |line| {
                let Some(core) = weak.upgrade() else { return };
                let mut s = core.state.lock().unwrap();
                if !s.bound
                    || !s
                        .slot
                        .as_ref()
                        .is_some_and(|slot| current.ptr_eq(&Arc::downgrade(slot)))
                {
                    return;
                }
                let text = core.line(StackState::Remote { pool: &name, line }, &passed);
                s.line = text.clone();
                drop(s);
                (core.o.say)(&text, REMOTE_SUMMARY_TOPIC);
            }),
        }
    }
    fn connect(&self, context: PoolContext) -> LaneReport {
        let remote = match (self.make)(context) {
            Ok(r) => r,
            Err(e) => return failed(e),
        };
        let entries = {
            let mut s = self.state.lock().unwrap();
            s.remote = Some(remote.clone());
            s.entries
                .iter()
                .filter_map(Weak::upgrade)
                .collect::<Vec<_>>()
        };
        if self.ended() {
            return LaneReport::new(LaneState::Unreachable);
        }
        for entry in entries {
            entry.prepare(&remote)
        }
        let mut report =
            remote
                .first_connect()
                .unwrap_or_else(|| match remote.share().reach_machine() {
                    Ok(_) => remote
                        .first_connect()
                        .unwrap_or_else(|| LaneReport::new(LaneState::Ready)),
                    Err(e) => failed(e),
                });
        if !matches!(
            report.state,
            LaneState::Ready | LaneState::Refused | LaneState::Unreachable
        ) {
            report
                .reason
                .get_or_insert_with(|| format!("its connect ended {}", report.state));
            report.state = LaneState::Unreachable;
        }
        report
    }
    fn bind(
        &self,
        name: Option<&str>,
        state: StackState<'_>,
        passes: &Passes,
        bound: Option<Arc<AtomicBool>>,
    ) {
        let line = self.line(state, &passes.passing);
        let mut s = self.state.lock().unwrap();
        if self.ended() {
            return;
        }
        s.bound = true;
        s.pool = name.map(String::from);
        s.line = line.clone();
        s.entries.clear();
        if let Some(bound) = bound {
            bound.store(true, Ordering::Release);
            s.remote_bound = Some(bound);
        }
        let remote = s.remote.clone();
        drop(s);
        if let Some(r) = &remote {
            r.connect_wakes()
        }
        (self.o.say)(name.unwrap_or_default(), REMOTE_POOL_TOPIC);
        (self.o.say)(&line, REMOTE_SUMMARY_TOPIC);
        if let Some(r) = remote {
            r.summarize()
        }
        (self.o.log)(&format!(
            "remote {}: bound to {}",
            stack_label(&self.o.stack),
            name.unwrap_or("this machine")
        ));
    }
}
fn failed(e: Error) -> LaneReport {
    let mut report = LaneReport::new(if matches!(e, Error::RemoteRefusal(_)) {
        LaneState::Refused
    } else {
        LaneState::Unreachable
    });
    report.reason = Some(e.to_string());
    report
}
