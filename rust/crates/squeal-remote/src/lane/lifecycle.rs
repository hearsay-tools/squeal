use super::*;
use crate::machine_share::backoff_ms;
use squeal_zone::iso::iso_string;
impl Lane {
    pub fn new(o: LaneOptions) -> Arc<Self> {
        let state = State {
            report: LaneReport::new(LaneState::NotConnected),
            comparing: None,
            session: None,
            commands: None,
            said: None,
            pending: vec![],
            failed: vec![],
            since: (o.now)(),
            retry: 0,
            waiting_for_wake: false,
            for_wait: false,
            failures: 0,
            not_run: 0,
            outage: false,
            was_ready: false,
            opened: o.config.planning == Planning::Local,
            unlisted: false,
            grant: None,
            runs: 0,
            plans: 0,
            sleeping: false,
            sleeping_core: None,
            also_here: vec![],
            placed: None,
            connecting: false,
            trying: 0,
        };
        let lane = Arc::new(Self {
            blobs: Mutex::new(BlobCache::new(o.env.root())),
            installed: Mutex::new(InstalledFingerprintCache::new(o.env.root())),
            o,
            state: Mutex::new(state),
            changed: Condvar::new(),
            closed: Arc::default(),
            attempt: AtomicU64::new(0),
            send: Mutex::new(()),
            unsent: Mutex::default(),
        });
        if lane.o.eager {
            lane.connect_now()
        }
        lane
    }
    pub(crate) fn target(&self) -> &str {
        self.o.config.label()
    }
    pub(super) fn when_lost(&self) -> WhenLost {
        let default = self.o.config.when_lost;
        self.o
            .slot
            .as_ref()
            .map_or(default, |s| s.when_lost(default))
    }
    pub(super) fn keyed(&self) -> bool {
        self.o.config.environment_mode == EnvironmentMode::RemoteKey
    }
    pub(super) fn ending(&self) -> bool {
        self.closed.load(Acquire) || self.o.share.as_ref().is_some_and(|s| s.ending())
    }
    pub(super) fn touch(&self, run: bool) {
        if (run || self.o.retry.current().is_none())
            && let Some(s) = &self.o.share
        {
            s.activity()
        }
    }
    pub(super) fn status(&self, text: &str) {
        (self.o.note)(&format!("remote {}: {text}", self.target()), "remote-lane")
    }
    pub fn report(&self) -> LaneReport {
        let mut report = self.state.lock().unwrap().report.clone();
        report.step = self.o.open_calls.step();
        report
    }
    /// Whether the machine that this lane is connected to now has shown that its
    /// environment and install are those of the keys.
    pub fn install_matches(&self) -> bool {
        self.state.lock().unwrap().session.is_some()
    }
    pub fn remote_grant(&self) -> Option<usize> {
        self.state.lock().unwrap().grant
    }
    pub fn connect_now(self: &Arc<Self>) {
        self.start(false, true, false)
    }
    pub fn reach_now(self: &Arc<Self>) {
        self.start(true, false, false)
    }
    /// One try more, for somebody who waits. If it reaches nobody, the next
    /// one comes when it would have come without it.
    pub fn reach_for_wait(self: &Arc<Self>) {
        self.start(true, false, true)
    }
    pub fn first_connect(self: &Arc<Self>) -> LaneReport {
        self.connect_now();
        self.wait_while(None, |s| s.trying > 0);
        self.report()
    }
    fn may_connect(&self, s: &mut State, force: bool) -> bool {
        if let Some(m) = &self.o.share {
            if m.wakes_spent() {
                return false;
            }
            if s.waiting_for_wake && m.asked_anew() {
                // A new request does not inherit the long pauses of the last.
                s.failures = 0;
                s.retry = s.retry.min((self.o.now)().saturating_add(backoff_ms(0)));
            }
        }
        let fresh = s.retry == 0;
        if !fresh && (self.o.now)() >= s.retry {
            return true;
        }
        if s.report.next_check_at.is_some() {
            return false;
        }
        let Some(m) = &self.o.share else {
            return fresh || force;
        };
        // A sibling may have answered the wake for this lane too.
        if s.waiting_for_wake && m.awake() {
            return true;
        }
        (fresh || s.waiting_for_wake || force) && m.allow_wake_retry(fresh, force)
    }
    /// Whether a planning call now would use a session or try to connect, and
    /// not only repeat the last refusal. As `may_connect`, but nothing changes.
    pub fn has_prospect(&self) -> bool {
        let s = self.state.lock().unwrap();
        if s.session.is_some() || s.connecting || s.sleeping || self.ending() {
            return true;
        }
        let share = self.o.share.as_ref();
        if share.is_some_and(|m| m.wakes_spent()) {
            return false;
        }
        let (fresh, now) = (s.retry == 0, (self.o.now)());
        if !fresh && now >= s.retry {
            return true;
        }
        if s.report.next_check_at.is_some() {
            return false;
        }
        share.map_or(fresh, |m| {
            // The call would shorten the lane's pause.
            let sooner = m.asked_anew() && s.retry > now.saturating_add(backoff_ms(0));
            s.waiting_for_wake && (sooner || m.awake())
                || (fresh || s.waiting_for_wake) && m.has_wake_retry(fresh)
        })
    }
    fn start(self: &Arc<Self>, force: bool, first: bool, for_wait: bool) {
        let mut s = self.state.lock().unwrap();
        let state = s.report.state;
        if self.ending()
            || s.sleeping
            || s.connecting
            || s.session.is_some()
            || (first && state != LaneState::NotConnected)
            || (force
                && (!matches!(state, LaneState::Unreachable | LaneState::Refused)
                    || s.report.next_check_at.is_some()))
            || !self.may_connect(&mut s, force)
        {
            return;
        }
        s.report = LaneReport::new(LaneState::Connecting);
        s.connecting = true;
        s.trying += 1;
        s.for_wait = for_wait;
        s.pending.clear();
        drop(s);
        self.touch(false);
        let lane = self.clone();
        thread::spawn(move || {
            lane.connect();
            let mut s = lane.state.lock().unwrap();
            s.trying -= 1;
            // Else a later one is under way already, and these are its own.
            if s.trying == 0 {
                s.comparing = None;
                s.connecting = false;
            }
            lane.changed.notify_all();
        });
    }
    pub(super) fn wait_while(&self, run: Option<&RunRequest>, pending: impl Fn(&State) -> bool) {
        let mut s = self.state.lock().unwrap();
        while pending(&s) && !self.ending() && !run.is_some_and(RunRequest::interrupted) {
            s = self
                .changed
                .wait_timeout(s, Duration::from_millis(10))
                .unwrap()
                .0;
        }
    }
    pub(super) fn ready(
        self: &Arc<Self>,
        wait: bool,
        run: Option<&RunRequest>,
    ) -> Option<Arc<Session>> {
        if wait {
            self.wait_while(run, |s| s.sleeping);
        }
        if run.is_some_and(RunRequest::interrupted) {
            return None;
        }
        self.start(false, false, false);
        if wait {
            self.wait_while(run, |s| s.trying > 0);
        }
        if self.ending() || run.is_some_and(RunRequest::interrupted) {
            return None;
        }
        let host = self.state.lock().unwrap().session.clone()?;
        if let Err(e) = host.call(|_| Ok(())) {
            self.down(Some(&host), e, None);
            return None;
        }
        Some(host)
    }
    fn connect(&self) {
        let mut host = match (self.o.connect)(&self.closed) {
            Ok(h) => h,
            Err(ConnectError::Host(e)) => return self.down(None, e, None),
            Err(ConnectError::Disk(e)) => {
                return self.down(
                    None,
                    Error::RemoteRefusal(e.text.into()),
                    Some(e.recheck_at),
                );
            }
        };
        let node = host.node.clone();
        let session = Arc::new(Session {
            commands: Arc::new(std::mem::take(&mut host.commands)),
            host,
            closed: Default::default(),
            core: Mutex::default(),
        });
        let mut s = self.state.lock().unwrap();
        if self.ending() {
            drop(s);
            let _ = session.close();
            return;
        }
        // Expose the comparing host to shutdown only, never to planning or runs.
        s.comparing = Some(session.clone());
        drop(s);
        self.status(&format!("connected (Node {node}), not yet compared"));
        let plans = self.o.config.planning == Planning::Remote;
        let checked = self
            .flush(&session)
            .and_then(|_| self.compare(&session, &[]))
            .and_then(|core| {
                if plans && let Err(e) = session.call(|h| h.call(Method::Affected, vec![array![]]))
                {
                    if matches!(e, Error::Lost { .. }) {
                        return Err(e);
                    }
                    (self.o.log)(&format!("its first affected failed: {e}"));
                }
                Ok(core)
            });
        let core = match checked {
            Ok(c) => c.machine,
            Err(e) => {
                let _ = session.close();
                return self.down(None, e, None);
            }
        };
        let mut s = self.state.lock().unwrap();
        if self.ending() {
            drop(s);
            let _ = session.close();
            return;
        }
        s.report = LaneReport::new(LaneState::Ready);
        s.for_wait = false;
        s.commands = Some(session.commands.clone());
        s.session = s.comparing.take();
        s.sleeping_core = None;
        s.unlisted = plans;
        if self.keyed() {
            s.report.machine = Some(remote_key::machine_text(&core))
        }
        let first = !s.was_ready;
        s.was_ready = true;
        let outage = std::mem::take(&mut s.outage);
        drop(s);
        if let Some(m) = &self.o.share {
            m.wake_answered();
        }
        if self.keyed() {
            (self.o.verified)(&core);
            (self.o.note)(
                &remote_key::remote_key_status_line(self.target(), &core),
                "remote-lane",
            );
        } else {
            self.status(&format!(
                "{} runs {}of {} go there (Node {node}; environment equal)",
                tiers_text(&self.o.config.lanes),
                if plans { "and planning " } else { "" },
                self.o.runner
            ))
        }
        self.commands(&RemotePolicy::from(&(self.o.policy)()));
        if outage || (first && (self.o.hooks.outage_before)()) {
            (self.o.hooks.recovered)()
        }
    }
    /// Without a session it is the end of a try.
    pub(super) fn down(&self, session: Option<&Arc<Session>>, e: Error, recheck: Option<i64>) {
        let refused = matches!(e, Error::RemoteRefusal(_));
        // It failed now, however long the close below takes.
        let now = (self.o.now)();
        // Before anybody hears of it: it would close the connection of a try
        // that is made on this news.
        if session.is_none() && !refused && !self.ending() {
            self.close_shared();
        }
        let mut s = self.state.lock().unwrap();
        if self.ending()
            || session.is_some_and(|h| !s.session.as_ref().is_some_and(|our| Arc::ptr_eq(h, our)))
        {
            return;
        }
        let old = s.session.take();
        s.sleeping_core = None;
        if old.is_some() || s.failures == 0 {
            s.since = now;
        }
        s.report = LaneReport::new(if refused {
            LaneState::Refused
        } else {
            LaneState::Unreachable
        });
        s.report.reason = Some(e.to_string());
        s.report.next_check_at = recheck;
        // What ran here meanwhile can be owed a run there (032-1263).
        s.outage |= self.when_lost() == WhenLost::Local;
        // A machine that was reached and refuses has answered. Its automatic
        // retries must not keep it awake.
        if refused && let Some(m) = self.o.share.as_ref().filter(|m| m.awake()) {
            m.wake_answered();
        }
        s.waiting_for_wake =
            recheck.is_none() && self.o.share.as_ref().is_some_and(|m| m.wake_failed());
        let for_wait = std::mem::take(&mut s.for_wait);
        s.retry = recheck.unwrap_or_else(|| {
            // A failed early wake must not push the ordinary deadline out, nor
            // a try for a wait, or an edit after it is told a minute late.
            if (s.waiting_for_wake || for_wait) && now < s.retry {
                return s.retry;
            }
            s.failures += 1;
            now.saturating_add(backoff_ms(s.failures - 1))
        });
        // One that sleeps, or answered no wake, is left alone until a request.
        let spent = self.o.share.as_ref().is_some_and(|m| m.wakes_spent());
        if recheck.is_none() && !s.waiting_for_wake && !spent {
            s.report.retry_at = Some(s.retry);
        }
        s.connecting = false;
        let line = self.line(&s);
        drop(s);
        if let Some(h) = old {
            let _ = h.close();
        }
        if session.is_some() && !refused {
            self.close_shared();
        }
        (self.o.log)(&format!("remote {}: {e}", self.target()));
        self.say(line);
    }
    fn close_shared(&self) {
        if let Some(m) = &self.o.share
            && let Err(err) = m.lost()
        {
            (self.o.log)(&err.to_string());
        }
    }
    pub(super) fn tell(&self) {
        let line = self.line(&self.state.lock().unwrap());
        self.say(line);
    }
    fn say(&self, line: Option<String>) {
        if let Some(line) = line {
            (self.o.note)(&line, "remote-lane");
        }
    }
    /// Why nothing runs there.
    fn line(&self, s: &State) -> Option<String> {
        let reason = s.report.reason.as_ref()?;
        let target = self.target();
        let then = if self.when_lost() == WhenLost::Local {
            "running here".into()
        } else {
            format!("{} files not run", s.not_run)
        };
        Some(if s.report.state == LaneState::Refused {
            format!("remote {target} refused: {reason}; {then}")
        } else {
            let since = iso_string(s.since as f64).unwrap_or_default();
            format!("remote {target} unreachable since {since} ({reason}); {then}")
        })
    }
}
