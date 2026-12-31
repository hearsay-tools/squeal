use super::width::Widths;
use super::*;
use squeal_remote::{lane::merge_reports, remote_key::MachineCore};

// One dispatch can invoke the same local adapter more than once. Keep its
// receivers here too: the engine can retire before the worker polls again.
#[derive(Default)]
pub(super) struct DispatchEvidence {
    active: bool,
    complete: Option<Value>,
    received: Vec<Value>,
    pub(super) current: Option<Pending<Value>>,
    pub(super) native: Option<Reply<Value>>,
    delivered: Option<bool>,
    ran: Option<Arc<str>>,
}
impl DispatchEvidence {
    pub(super) fn start() -> Self {
        Self {
            active: true,
            ..Self::default()
        }
    }
    fn check_active(&self) -> Result<()> {
        if !self.active {
            return Err("dispatch retired".into());
        }
        Ok(())
    }
    pub(super) fn complete(&mut self, report: &Value) {
        if self.active {
            self.complete = Some(report.clone());
        }
    }
    pub(super) fn has_legs(&self) -> bool {
        !self.received.is_empty() || self.current.is_some() || self.native.is_some()
    }
    /// The runner is done. Only what the run left behind still ends.
    fn answered(&self) -> bool {
        self.current.as_ref().is_some_and(Pending::answered)
    }
    // Submit and register the receiver under the same lock. Never hold it
    // while waiting for an answer, a receipt or a client to open or close.
    pub(super) fn begin(&mut self) -> Result<()> {
        self.check_active()?;
        if self.current.is_some() || self.native.is_some() {
            return Err("previous local leg still pending".into());
        }
        Ok(())
    }
    /// The local selection of one native leg.
    pub(super) fn record_selection(&mut self, leg: Option<&Arc<str>>) {
        let same = self.ran.is_none() || self.ran.as_ref() == leg;
        // Legs of two selections prove neither. No fingerprint is empty.
        self.ran = if same { leg.cloned() } else { Some("".into()) };
    }
    pub(super) fn record_delivery(&mut self, delivered: bool) {
        // A later negative receipt (e.g. Stop after Signal) cannot undo delivery.
        if self.active {
            self.delivered = Some(self.delivered.unwrap_or(false) || delivered);
        }
    }
    pub(super) fn poll(&mut self) -> Result<Option<&Value>> {
        self.check_active()?;
        let reply = if let Some(call) = &mut self.current {
            call.try_take()
        } else {
            self.native.as_ref().and_then(Reply::try_take)
        };
        let Some(reply) = reply else { return Ok(None) };
        self.current = None;
        self.native = None;
        let report = reply.map_err(err)?;
        self.receive(report)?;
        Ok(self.received.last())
    }
    fn receive(&mut self, report: Value) -> Result<()> {
        if [
            "remote",
            "fileRemotes",
            "executedCore",
            "fileCores",
            "remoteRuntimeUnmade",
        ]
        .iter()
        .any(|k| report.get(k).is_some())
        {
            return Err("unexpected remote provenance from local adapter".into());
        }
        self.received.push(report);
        Ok(())
    }
    pub(super) fn retire(&mut self) -> Option<Value> {
        let mut state = std::mem::take(self);
        if let Some(report) = state.complete {
            return Some(report);
        }
        // A missing or invalid last reply cannot erase earlier evidence.
        let _ = state.poll();
        match state.received.len() {
            0 | 1 => state.received.pop(),
            _ => {
                let parts = state
                    .received
                    .into_iter()
                    .map(|r| ("here", r))
                    .collect::<Vec<_>>();
                Some(merge_reports(&parts))
            }
        }
    }
    pub(super) fn handoff(&mut self) -> Option<bool> {
        std::mem::take(self).delivered
    }
}

/// The evidence of each dispatch the engine has not settled yet, by run id.
#[derive(Default)]
pub(super) struct Dispatches(Mutex<HashMap<String, Arc<Mutex<DispatchEvidence>>>>);
impl Dispatches {
    pub(super) fn start(&self, run: &str) -> Arc<Mutex<DispatchEvidence>> {
        let evidence = Arc::new(Mutex::new(DispatchEvidence::start()));
        let mut all = self.0.lock().unwrap();
        all.insert(run.to_owned(), evidence.clone());
        evidence
    }
    pub(super) fn of(&self, run: &RunRequest) -> Result<Arc<Mutex<DispatchEvidence>>> {
        let all = self.0.lock().unwrap();
        let own = run.options["runId"].as_str().and_then(|id| all.get(id));
        own.cloned().ok_or_else(|| "dispatch retired".into())
    }
    pub(super) fn ran(&self, run: &str) -> Option<Arc<str>> {
        let all = self.0.lock().unwrap();
        all.get(run)?.lock().unwrap().ran.clone()
    }
    pub(super) fn end(&self, run: &str) -> Option<Arc<Mutex<DispatchEvidence>>> {
        self.0.lock().unwrap().remove(run)
    }
}

/// The one local session. Its runs and calls overlap, so none of them holds
/// this lock while it waits for an answer.
#[derive(Default)]
pub(super) struct Opened {
    client: Option<Client>,
    /// Which session `client` is: a run must not drop the one after its own.
    number: u64,
    /// When each run on it must have answered.
    runs: HashMap<i64, Instant>,
    /// It started on another Node than its lanes have, and starts no more.
    moved: Option<String>,
}
impl Opened {
    fn take(&mut self) -> Option<Client> {
        self.runs.clear();
        self.client.take()
    }
    fn session(&mut self, number: u64) -> Option<&mut Client> {
        self.client.as_mut().filter(|_| self.number == number)
    }
}

pub(super) struct Local {
    pub(super) evidence: Arc<Dispatches>,
    pub(super) client: Mutex<Opened>,
    pub(super) launch: Arc<Launch>,
    pub(super) kind: HostRunner,
    pub(super) options: Value,
    pub(super) policy: Value,
    /// What the lanes of this host compare with.
    pub(super) machine: MachineCore,
    /// For a Node that is another one (`remote/node.rs`).
    pub(super) said: crate::assembly::remote::Said,
    pub(super) pid: Arc<AtomicI64>,
    pub(super) call: Duration,
    pub(super) cancel: Duration,
    pub(super) close: Duration,
    pub(super) events: mpsc::Sender<Event>,
    pub(super) omitted: Arc<AtomicI64>,
    /// What this host last said. Its lists alone pass it on to `omitted`.
    pub(super) left_out: AtomicI64,
    pub(super) widths: Widths,
}
pub(super) fn left_out(v: &HostValues) -> i64 {
    v.left_out().map_or(-1, |n| n as i64)
}
/// The engine puts the protocol before it again, as for a host without a lane.
fn err(e: ClientError) -> Error {
    e.why().into()
}
impl Local {
    pub(super) fn separate(&self, events: mpsc::Sender<Event>) -> Arc<Self> {
        Arc::new(Self {
            evidence: Arc::default(),
            client: Mutex::default(),
            launch: self.launch.clone(),
            kind: self.kind,
            options: self.options.clone(),
            policy: self.policy.clone(),
            machine: self.machine.clone(),
            said: self.said.clone(),
            pid: Arc::default(),
            call: self.call,
            cancel: self.cancel,
            close: self.close,
            events,
            omitted: Arc::default(),
            left_out: AtomicI64::default(),
            widths: self.widths.seeded(),
        })
    }
    fn open<'a>(&self, state: &'a mut Opened) -> Result<&'a mut Client> {
        let Opened {
            client,
            number,
            moved,
            ..
        } = state;
        if let Some(text) = moved {
            return Err(text.as_str().into());
        }
        let slot = match client {
            Some(client) => return Ok(client),
            none => none,
        };
        let l = &self.launch;
        let client = Client::start(
            Launch {
                program: l.program.clone(),
                cwd: l.cwd.clone(),
                cli: l.cli.clone(),
                temp: l.temp.clone(),
                env: l.env.clone(),
                nice: l.nice,
                sweeps: l.sweeps,
            },
            self.kind,
            self.options.clone(),
            self.policy.clone(),
            self.call,
        )
        .map_err(err)?;
        let host = &client.started().host;
        let (was, now) = (&self.machine, MachineCore::try_from(host)?);
        if now != *was {
            // Its lanes hold the other one. The engine takes this one over and
            // starts them again.
            let text = format!(
                "Node here is now {} ({}) and was {} ({}); Squeal starts its runners again",
                now.node_version, now.arch, was.node_version, was.arch
            );
            let identity = Identity::host(client.started()).map_err(|e| e.to_string())?;
            let program = executable::running(client.started().host.pid);
            *self.said.lock().unwrap() = Some((now, identity, program));
            return Err(moved.insert(text).as_str().into());
        }
        self.pid.store(host.pid, Ordering::Release);
        let values = &client.started().values;
        self.left_out.store(left_out(values), Ordering::Release);
        self.widths.set(&values.widths);
        *number += 1;
        Ok(slot.insert(client))
    }
    fn wait(
        &self,
        evidence: &Mutex<DispatchEvidence>,
        session: u64,
        id: i64,
        run: &RunRequest,
    ) -> Result<Value> {
        let mut report = None;
        let mut delivery: Option<CancelDelivery> = None;
        let mut deadline = None;
        let mut credit_stop = false;

        loop {
            if let Some(reply) = evidence.lock().unwrap().poll()? {
                report = Some(reply.clone());
            }
            if let Some(c) = self.client.lock().unwrap().session(session) {
                self.drain(c)?;
            }
            if let Some(answer) = delivery.as_mut().and_then(CancelDelivery::try_take) {
                let mut evidence = evidence.lock().unwrap();
                evidence.check_active()?;
                let delivered = answer.map_err(err)?;
                if credit_stop {
                    evidence.record_delivery(delivered);
                }
                delivery = None;
            }
            if delivery.is_none()
                && let Some(report) = report
            {
                return Ok(report);
            }
            let requested = run.cancelled();
            if deadline.is_none() && (requested || run.stopping()) {
                credit_stop = requested;
                deadline = Some(Instant::now() + self.cancel);
                // Without the session, the next poll says that the run is lost.
                if let Some(c) = self.client.lock().unwrap().session(session) {
                    let sent = c.cancel_with(id, CancelCause::Stop, self.cancel);
                    delivery = Some(sent.map_err(err)?);
                }
            } else if deadline.is_some_and(|end| Instant::now() >= end)
                && !evidence.lock().unwrap().answered()
            {
                return Err("local run did not stop within cancellation grace".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn drain(&self, client: &Client) -> Result<()> {
        while let Ok(event) = client.events().try_recv() {
            if let Event::BeforeForce { run, .. } = &event {
                client.notice(Notice::Forced(*run)).map_err(err)?;
            }
            if let Event::Values(v) = &event {
                self.left_out.store(left_out(v), Ordering::Release);
                self.widths.set(&v.widths);
            }
            let _ = self.events.send(event);
        }
        Ok(())
    }
}
impl Adapter for Local {
    fn call(&self, m: Method, args: Vec<Value>) -> Result<Value> {
        let (session, call) = {
            let mut state = self.client.lock().unwrap();
            // A call that replaces the instance waits for the runs on it.
            let left = state.runs.values().max().map_or(Duration::ZERO, |at| {
                at.saturating_duration_since(Instant::now())
            });
            let sent = self.open(&mut state)?.request(m, args, self.call + left);
            (state.number, sent.map_err(err)?)
        };
        let answer = call.wait().map_err(err)?;
        // A session that a run just dropped can no longer say what it left out.
        let mut left = -1;
        if let Some(c) = self.client.lock().unwrap().session(session) {
            self.drain(c)?;
            left = self.left_out.load(Ordering::Acquire);
        }
        if m == Method::TestFiles {
            self.omitted.store(left, Ordering::Release);
        }
        if m == Method::Environment {
            squeal_wire::runner::environments(answer.clone(), &Default::default())?;
        }
        Ok(answer)
    }
    fn run(&self, files: &[Value], run: &RunRequest) -> Result<Value> {
        let evidence = self.evidence.of(run)?;
        std::fs::create_dir_all(&run.logs)?;
        let budget =
            Duration::from_millis(run.options["timeoutMs"].as_i64().unwrap_or(3_600_000) as u64)
                + self.cancel;
        let files = files.into();
        let options = run.options.clone();
        let (session, id) = {
            let mut state = self.client.lock().unwrap();
            let c = self.open(&mut state)?;
            let mut evidence = evidence.lock().unwrap();
            evidence.begin()?;
            let call = c.run_pending(files, options, budget).map_err(err)?;
            let id = evidence.current.insert(call).id();
            state.runs.insert(id, Instant::now() + budget);
            (state.number, id)
        };
        let answer = self.wait(&evidence, session, id, run);
        let mut state = self.client.lock().unwrap();
        if state.session(session).is_some() {
            state.runs.remove(&id);
            if answer.is_err() {
                // Do not wait on close for a retired or failed transport.
                state.take();
            }
        }
        answer
    }
    /// TS `WidthAnswers.of` from one view of the local table (r4), never
    /// the client: every file and both `want` and `least` of one ask.
    fn tier_sizer(&self) -> TierSizer<'_> {
        Box::new(self.widths.sizer())
    }
    fn close(&self) -> Result<()> {
        if let Some(c) = self.client.lock().unwrap().take() {
            c.close(self.close).map_err(err)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::array;

    fn leg(path: &str) -> Value {
        object! {"end"=>"completed", "durationMs"=>1, "completedFiles"=>array![path],
        "results"=>array![path], "fileErrors"=>array![], "observed"=>array![path], "failure"=>Value::Null}
    }

    #[test]
    fn retirement_merges_every_local_leg_in_order() {
        let mut state = DispatchEvidence::start();
        let crash = object! {"end"=>"crashed", "fileErrors"=>array!["b"], "failure"=>"oops"};
        let parts = [("here", leg("a")), ("here", crash), ("here", leg("c"))];
        for (_, report) in &parts {
            state.receive(report.clone()).unwrap();
        }
        assert_eq!(state.retire(), Some(merge_reports(&parts)));
        assert_eq!(state.retire(), None);
    }

    #[test]
    fn complete_remote_or_split_answer_wins_during_close() {
        let remote = object! {"remote"=>"box", "completedFiles"=>array!["b"]};
        for split in [false, true] {
            let mut state = DispatchEvidence::start();
            let answer = if split {
                state.receive(leg("a")).unwrap();
                merge_reports(&[("here", leg("a")), ("remote box", remote.clone())])
            } else {
                remote.clone()
            };
            let evidence = Mutex::new(state);
            after_run(&evidence, Ok(answer.clone()), || {
                assert_eq!(evidence.lock().unwrap().retire(), Some(answer));
            })
            .unwrap();
        }
    }

    fn native(report: Option<Value>) -> Reply<Value> {
        let (tx, rx) = mpsc::channel();
        if let Some(report) = report {
            tx.send(Ok(report)).unwrap();
        }
        Reply {
            rx,
            started: Instant::now(),
            budget: Duration::from_secs(5),
        }
    }

    #[test]
    fn native_leg_survives_loss_of_next_worker_call() {
        let mut state = DispatchEvidence::start();
        state.begin().unwrap();
        state.native = Some(native(Some(leg("a"))));
        assert_eq!(state.poll().unwrap(), Some(&leg("a")));
        state.begin().unwrap();
        state.native = Some(native(None));
        assert_eq!(state.retire(), Some(leg("a")));
    }

    #[test]
    fn local_provenance_is_checked_before_retention() {
        let mut state = DispatchEvidence::start();
        state.receive(leg("a")).unwrap();
        assert!(state.receive(object! {"remote"=>"box"}).is_err());
        assert_eq!(state.retire(), Some(leg("a")));
    }

    #[test]
    fn delivery_is_monotone_until_handoff_or_loss() {
        let mut state = DispatchEvidence::start();
        state.record_delivery(false);
        assert_eq!(state.handoff(), Some(false));
        let mut state = DispatchEvidence::start();
        state.record_delivery(false);
        state.record_delivery(true);
        state.begin().unwrap();
        state.record_delivery(false);
        assert_eq!(state.handoff(), Some(true));
        let mut state = DispatchEvidence::start();
        state.record_delivery(true);
        state.retire();
        state.record_delivery(true);
        assert_eq!(state.handoff(), None);
    }

    #[test]
    fn normal_handoff_releases_the_local_fallback() {
        let mut state = DispatchEvidence::start();
        state.receive(leg("a")).unwrap();
        state.record_delivery(true);
        state.complete(&leg("a"));
        assert_eq!(state.handoff(), Some(true));
        assert_eq!(state.handoff(), None);
        state.record_delivery(true);
        state.complete(&leg("late"));
        assert_eq!(state.delivered, None);
        assert_eq!(state.retire(), None);
    }
}
