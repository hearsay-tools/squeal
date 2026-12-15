//! Keep the blocking adapter (including planning and fallback) on its own worker.
use super::*;
use crate::assembly::remote::Remote;
use squeal_remote::{
    connect::{Error, Result},
    daemon_lane::{LaneSpec, Runner},
    lane::{Adapter, Permits, RunRequest},
    settings::REMOTE_RUNNERS,
};
use squeal_wire::{Client, Event, Launch, Method, Notice};
use std::sync::{Mutex, atomic::AtomicI64, mpsc};
use std::time::Instant;

struct Local {
    client: Mutex<Option<Client>>,
    launch: Arc<Launch>,
    kind: HostRunner,
    options: Value,
    policy: Value,
    machine: squeal_remote::remote_key::MachineCore,
    pid: Arc<AtomicI64>,
    call: Duration,
    close: Duration,
    events: mpsc::Sender<Event>,
    omitted: Arc<AtomicI64>,
}
fn err(e: ClientError) -> Error {
    e.to_string().into()
}
impl Local {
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
struct ReturnPermit(squeal_scheduler::capacity::Permit);
impl Permits for ReturnPermit {
    fn away(&self) {
        self.0.away()
    }
    fn back(&self, run: &RunRequest) -> Option<usize> {
        let want = run.options["workers"].as_i64()? as usize;
        while !run.cancelled() {
            let n = self.0.back(want)?;
            if n > 0 {
                return Some(n);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }
}

type Task = Box<dyn FnOnce(&Runner, Arc<AtomicBool>) + Send>;
pub(in crate::assembly) struct Routed {
    pub runner: Arc<Runner>,
    // Close the channel before Worker::drop joins, including on an unwind.
    pub(super) tx: mpsc::Sender<Task>,
    pub worker: Worker,
    pub identity: Identity,
    pub pid: Arc<AtomicI64>,
    pub events: mpsc::Receiver<Event>,
    pub omitted: Arc<AtomicI64>,
    handoff: Option<squeal_scheduler::capacity::Handoff>,
}
impl Routed {
    pub(in crate::assembly) fn start(
        reg: &Registration,
        launch: Launch,
        kind: HostRunner,
        options: Value,
        policy: Value,
        remote: &Remote,
    ) -> io::Result<Host> {
        let identity = remote.identity.clone().unwrap();
        let pid = Arc::new(AtomicI64::new(std::process::id().into()));
        let (send, events) = mpsc::channel();
        let omitted = Arc::<AtomicI64>::default();
        let local = Arc::new(Local {
            client: Mutex::default(),
            launch: Arc::new(launch),
            kind,
            options: options.clone(),
            policy: policy.clone(),
            machine: remote.machine.clone(),
            pid: pid.clone(),
            call: reg.call_timeout,
            close: reg.close_timeout,
            events: send.clone(),
            omitted: omitted.clone(),
        });
        let runner = *REMOTE_RUNNERS
            .iter()
            .find(|r| r.id() == kind.as_str())
            .unwrap();
        let mut spec = LaneSpec::new(runner, local, options, Arc::new(move || policy.clone()));
        spec.event = Arc::new(move |event| {
            let _ = send.send(event.clone());
        });
        let shared = remote.handle.as_ref().unwrap();
        let runner = Arc::new(shared.wrap(spec));
        let (tx, rx) = mpsc::channel::<Task>();
        let lane = runner.clone();
        let worker = Worker::start(move |_, stop| {
            for call in rx {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                call(&lane, stop.clone());
            }
            lane.close().map_err(io::Error::other)
        })?;
        Ok(Host::Routed(Box::new(Self {
            runner,
            worker,
            identity,
            pid,
            events,
            omitted,
            tx,
            handoff: remote.handoff.clone(),
        })))
    }
    pub(in crate::assembly) fn submit<T: Send + 'static>(
        &self,
        budget: Duration,
        call: impl FnOnce(&Runner, Arc<AtomicBool>) -> io::Result<T> + Send + 'static,
    ) -> std::result::Result<Reply<T>, ClientError> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(Box::new(move |runner, stop| {
                let _ = tx.send(call(runner, stop));
            }))
            .map_err(|_| ClientError::Closed)?;
        Ok(Reply {
            rx,
            started: Instant::now(),
            budget,
        })
    }
    pub(super) fn run(
        &self,
        files: &[TestFileRef],
        options: Value,
        budget: Duration,
    ) -> std::result::Result<Run, ClientError> {
        let files = files.iter().map(TestFileRef::json).collect::<Vec<_>>();
        let logs = PathBuf::from(options["logDir"].as_str().unwrap());
        let mut run = RunRequest::new(options, logs);
        if let Some(h) = &self.handoff {
            run.permits = Some(Arc::new(ReturnPermit(h.flight())));
        }
        let cancel = run.cancel.clone();
        let reply = self.submit(budget, move |r, stop| {
            run.stop = stop;
            r.run(&files, &run).map_err(io::Error::other)
        })?;
        Ok(Run::Native(reply, cancel))
    }
}
