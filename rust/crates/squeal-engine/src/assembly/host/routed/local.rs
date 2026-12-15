use super::*;
pub(super) struct Local {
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
            .request(Method::Run, vec![files.into(), run.options.clone()], budget)
            .map_err(err)?;
        let id = call.id();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(call.wait());
        });
        let mut sent = false;
        loop {
            self.drain(c)?;
            if run.cancelled() && !sent {
                sent = true;
                c.cancel(id, Cancel::Stop, None, self.close).map_err(err)?;
            }
            match rx.recv_timeout(Duration::from_millis(5)) {
                Ok(reply) => {
                    self.drain(c)?;
                    let report = reply.map_err(err)?;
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
                    return Ok(report);
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("local host disappeared".into());
                }
                _ => (),
            }
        }
    }
    fn close(&self) -> Result<()> {
        if let Some(c) = self.client.lock().unwrap().take() {
            c.close(self.close).map_err(err)?;
        }
        Ok(())
    }
}
