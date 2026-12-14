use super::*;
use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread::{self, JoinHandle},
    time::Instant,
};

pub(super) enum Request {
    Discover(Sender<io::Result<Discovery>>),
    Run(Job, Sender<io::Result<Value>>),
}

pub(super) struct Job {
    pub files: Vec<TestFileRef>,
    pub logs: PathBuf,
    pub run_id: String,
    pub timeout: u64,
    pub workers: usize,
    pub cancel: Arc<AtomicBool>,
}
impl Job {
    pub fn pool<U>(&self) -> ProcessPoolOptions<'_, U> {
        ProcessPoolOptions {
            timeout_ms: Some(self.timeout),
            concurrency: Some(self.workers),
            cancel: Some(&self.cancel),
            kill_grace_ms: 250,
            ..Default::default()
        }
    }
}

pub(in crate::assembly) struct Reply<T> {
    rx: Receiver<io::Result<T>>,
    started: Instant,
    budget: Duration,
}
impl<T> Reply<T> {
    pub fn try_take(&self) -> Option<Result<T, ClientError>> {
        Some(match self.rx.try_recv() {
            Ok(v) => v.map_err(Into::into),
            Err(TryRecvError::Disconnected) => Err(ClientError::Closed),
            Err(TryRecvError::Empty) if self.started.elapsed() < self.budget => return None,
            Err(_) => Err(ClientError::Lost {
                reason: "native host deadline".into(),
                timed_out: true,
                stderr: String::new(),
            }),
        })
    }
}

pub(in crate::assembly) struct Worker {
    tx: Option<Sender<Request>>,
    thread: Option<JoinHandle<io::Result<()>>>,
    cancel: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}
impl Worker {
    pub(super) fn start(
        serve: impl FnOnce(Receiver<Request>, Arc<AtomicBool>) -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::<AtomicBool>::default();
        let token = stop.clone();
        let thread = thread::Builder::new()
            .name("native runner".into())
            .spawn(move || serve(rx, token))?;
        Ok(Self {
            tx: Some(tx),
            thread: Some(thread),
            cancel: Arc::default(),
            stop,
        })
    }
    fn send<T>(
        &self,
        budget: Duration,
        request: impl FnOnce(Sender<io::Result<T>>) -> Request,
    ) -> Result<Reply<T>, ClientError> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .as_ref()
            .unwrap()
            .send(request(tx))
            .map_err(|_| ClientError::Closed)?;
        Ok(Reply {
            rx,
            started: Instant::now(),
            budget,
        })
    }
    pub fn discover(&self, budget: Duration) -> Result<Reply<Discovery>, ClientError> {
        self.send(budget, Request::Discover)
    }
    pub(super) fn run(
        &mut self,
        files: &[TestFileRef],
        options: Value,
        budget: Duration,
    ) -> Result<Run, ClientError> {
        self.cancel = Arc::default();
        let job = Job {
            files: files.to_vec(),
            run_id: options["runId"].as_str().unwrap().into(),
            logs: options["logDir"].as_str().unwrap().into(),
            timeout: options["timeoutMs"].as_i64().unwrap_or(3_600_000) as u64,
            workers: options["workers"].as_i64().unwrap() as usize,
            cancel: self.cancel.clone(),
        };
        Ok(Run::Native(
            self.send(budget, |tx| Request::Run(job, tx))?,
            self.cancel.clone(),
        ))
    }
    pub(super) fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.cancel.store(true, Ordering::Release);
        self.tx.take();
    }
    pub(super) fn finished(&self) -> bool {
        self.thread.as_ref().unwrap().is_finished()
    }
    pub(in crate::assembly) fn join(mut self) -> io::Result<()> {
        self.stop();
        self.thread
            .take()
            .unwrap()
            .join()
            .map_err(|_| io::Error::other("native runner panicked"))?
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
        if let Some(worker) = self.thread.take()
            && !matches!(worker.join(), Ok(Ok(())))
        {
            eprintln!("native runner cleanup failed");
        }
    }
}

impl WorktreeEngine {
    pub(in crate::assembly) fn retire_hosts(&mut self) -> io::Result<()> {
        self.stop_probe();
        let mut result = Ok(());
        for host in self.hosts.drain(..) {
            let mut worker = match host {
                Host::Pytest(w) | Host::Process(w) | Host::Container(w) => w,
                Host::Js(h) => {
                    let budget = self.reg.close_timeout;
                    // drain already reported this loss. The transport is
                    // terminal: sending Close again only repeats that error
                    // and schedules a second retry instead of recovery.
                    let lost = self.problem.is_some() && h.lost().is_some();
                    match Worker::start(move |_, _| {
                        if lost {
                            drop(h);
                            Ok(())
                        } else {
                            h.close(budget).map_err(io::Error::other)
                        }
                    }) {
                        Ok(w) => w,
                        Err(e) => {
                            result = Err(e);
                            continue;
                        }
                    }
                }
            };
            worker.stop();
            self.retiring.push(worker);
        }
        result
    }
    pub(in crate::assembly) fn reap_finished(&mut self) -> io::Result<()> {
        while self.retiring.last().is_some_and(Worker::finished) {
            self.retiring.pop().unwrap().join()?;
        }
        self.release_logs();
        Ok(())
    }
}

pub(super) fn process(
    tree: Arc<WorktreeEnv>,
    project: ProcessProject,
    nice: u8,
    rx: Receiver<Request>,
) -> io::Result<()> {
    let mut host = GenericProcessHost::new(&tree);
    host.nice = nice;
    for request in rx {
        match request {
            Request::Discover(tx) => {
                let producer = Producer {
                    identity: Identity::native(),
                    env: tree.clone(),
                };
                let runner = RunnerEnvironment {
                    project: project.project.clone(),
                    runner_name: "process".into(),
                    runner_version: "1".into(),
                    adapter_version: "1".into(),
                    resolved_config: squeal_json::to_string(&object! {"argv"=>&project.argv}),
                    files: vec![],
                };
                let _ = tx.send(Ok(Discovery::new(
                    producer,
                    runner,
                    vec![project.file.clone()],
                )));
            }
            Request::Run(job, tx) => {
                let command = ProcessCommand::new(
                    &project.argv[0],
                    &project.argv[1..],
                    job.logs.join("out"),
                    job.logs.join("err"),
                );
                let start = Instant::now();
                let result = host.run(&command, &job.pool());
                let mut report = report::Report::default();
                report.command(
                    &job.files[0],
                    result.outcome,
                    result.expired,
                    result.cancelled,
                    start.elapsed(),
                );
                let _ = tx.send(Ok(report.finish()));
            }
        }
    }
    Ok(())
}

/// The reaper owns all handles and run logs even after the caller's single
/// close deadline. Container removal deliberately survives cancellation.
pub(in crate::assembly) fn shutdown(
    workers: Vec<Worker>,
    logs: Vec<logs::RunLogs>,
    budget: Duration,
) -> io::Result<()> {
    if workers.is_empty() && logs.is_empty() {
        return Ok(());
    }
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut result = Ok(());
        for worker in workers {
            result = result.and(worker.join());
        }
        for logs in logs {
            result = result.and(logs.cleanup());
        }
        if let Err(mpsc::SendError(Err(error))) = tx.send(result) {
            eprintln!("late host cleanup failed: {error}");
        }
    });
    rx.recv_timeout(budget)
        .map_err(|e| io::Error::new(io::ErrorKind::TimedOut, format!("host shutdown: {e}")))?
}
