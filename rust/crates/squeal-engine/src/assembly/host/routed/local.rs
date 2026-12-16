use super::*;

// The engine's grace can expire before the worker gets its next turn.
// Share only the non-blocking run receiver, never the client lock, so the
// owner can drain it before retirement. No wire annotations.
#[derive(Default)]
pub(super) enum LocalRun {
    #[default]
    Idle,
    Pending(Pending<Value>),
    Received(Value),
    Returned {
        delivered: bool,
        // Stop may still arrive while the lane closes a pass adapter or
        // filters the answer. Keep the raw reply until the owner's handoff.
        evidence: Value,
    },
}
impl LocalRun {
    fn poll(&mut self) -> Result<()> {
        if matches!(self, Self::Idle) {
            return Err("local run retired".into());
        }
        if let Self::Pending(call) = self
            && let Some(reply) = call.try_take()
        {
            *self = Self::Received(reply.map_err(err)?);
        }
        Ok(())
    }
    pub(super) fn retire(&mut self) -> Option<Value> {
        match std::mem::take(self) {
            Self::Pending(mut call) => call.try_take()?.ok(),
            Self::Received(report) => Some(report),
            Self::Returned { evidence, .. } => Some(evidence),
            _ => None,
        }
    }
    pub(super) fn handoff(&mut self) -> Option<bool> {
        match std::mem::take(self) {
            Self::Idle => None,
            Self::Returned { delivered, .. } => Some(delivered),
            _ => Some(false),
        }
    }
}

pub(super) struct Local {
    pub(super) terminal: Arc<Mutex<LocalRun>>,
    pub(super) client: Mutex<Option<Client>>,
    pub(super) launch: Arc<Launch>,
    pub(super) kind: HostRunner,
    pub(super) options: Value,
    pub(super) policy: Value,
    pub(super) machine: squeal_remote::remote_key::MachineCore,
    pub(super) pid: Arc<AtomicI64>,
    pub(super) call: Duration,
    pub(super) close: Duration,
    pub(super) events: mpsc::Sender<Event>,
    pub(super) omitted: Arc<AtomicI64>,
}
fn err(e: ClientError) -> Error {
    e.to_string().into()
}
impl Local {
    pub(super) fn separate(&self) -> Arc<Self> {
        Arc::new(Self {
            terminal: self.terminal.clone(),
            client: Mutex::default(),
            launch: self.launch.clone(),
            kind: self.kind,
            options: self.options.clone(),
            policy: self.policy.clone(),
            machine: self.machine.clone(),
            pid: Arc::default(),
            call: self.call,
            close: self.close,
            events: self.events.clone(),
            omitted: Arc::default(),
        })
    }
    fn open<'a>(&self, state: &'a mut Option<Client>) -> Result<&'a mut Client> {
        if let Some(client) = state {
            return Ok(client);
        }
        let l = &self.launch;
        let client = Client::start(
            Launch {
                program: l.program.clone(),
                cwd: l.cwd.clone(),
                cli: l.cli.clone(),
                temp: l.temp.clone(),
                env: l.env.clone(),
            },
            self.kind,
            self.options.clone(),
            self.policy.clone(),
            self.call,
        )
        .map_err(err)?;
        let host = &client.started().host;
        if squeal_remote::remote_key::MachineCore::try_from(host)? != self.machine {
            return Err("remote registration Node identity changed".into());
        }
        self.pid.store(host.pid, Ordering::Release);
        self.omitted.store(
            client.started().values.omitted_test_files,
            Ordering::Release,
        );
        Ok(state.insert(client))
    }
    fn wait(&self, c: &mut Client, call: Pending<Value>, run: &RunRequest) -> Result<Value> {
        let id = call.id();
        *self.terminal.lock().unwrap() = LocalRun::Pending(call);
        let mut delivery: Option<CancelDelivery> = None;
        let mut deadline = None;
        let mut delivered = false;
        loop {
            self.terminal.lock().unwrap().poll()?;
            self.drain(c)?;
            if let Some(answer) = delivery.as_mut().and_then(CancelDelivery::try_take) {
                delivered = answer.map_err(err)?;
                delivery = None;
            }
            if delivery.is_none() {
                let mut terminal = self.terminal.lock().unwrap();
                if let LocalRun::Received(report) = &mut *terminal {
                    let report = std::mem::replace(report, Value::Null);
                    *terminal = LocalRun::Returned {
                        delivered,
                        evidence: report.clone(),
                    };
                    return Ok(report);
                }
            }
            if run.cancelled() && deadline.is_none() {
                deadline = Some(Instant::now() + self.close);
                delivery = Some(
                    c.cancel_with(id, CancelCause::Stop, self.close)
                        .map_err(err)?,
                );
            } else if deadline.is_some_and(|end| Instant::now() >= end) {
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
                self.omitted.store(v.omitted_test_files, Ordering::Release);
            }
            let _ = self.events.send(event);
        }
        Ok(())
    }
}
impl Adapter for Local {
    fn call(&self, m: Method, args: Vec<Value>) -> Result<Value> {
        let mut guard = self.client.lock().unwrap();
        let c = self.open(&mut guard)?;
        let answer = c
            .request(m, args, self.call)
            .map_err(err)?
            .wait()
            .map_err(err)?;
        self.drain(c)?;
        if m == Method::Environment {
            squeal_wire::runner::environments(answer.clone())?;
        }
        Ok(answer)
    }
    fn run(&self, files: &[Value], run: &RunRequest) -> Result<Value> {
        let mut guard = self.client.lock().unwrap();
        let c = self.open(&mut guard)?;
        std::fs::create_dir_all(&run.logs)?;
        let budget =
            Duration::from_millis(run.options["timeoutMs"].as_i64().unwrap_or(3_600_000) as u64)
                + self.close;
        let call = c
            .run_pending(files.into(), run.options.clone(), budget)
            .map_err(err)?;
        let report = self.wait(c, call, run).inspect_err(|_| {
            // Do not wait on close for a retired or failed transport.
            guard.take();
        })?;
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
        Ok(report)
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

    #[test]
    fn normal_handoff_releases_the_local_fallback() {
        let mut terminal = LocalRun::Returned {
            delivered: false,
            evidence: object! {"end"=>"completed"},
        };
        assert_eq!(terminal.handoff(), Some(false));
        assert!(matches!(terminal, LocalRun::Idle));
        assert!(terminal.retire().is_none());
    }
}
