mod retirement;
use super::*;
use squeal_remote::connect::OpenCalls;
use squeal_wire::{Ring, runner::InvalidatedPath};
use std::{
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    sync::{
        OnceLock, Weak,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

pub(super) enum Request {
    Discover(Asked, Answer<Discovery>),
    Run(Job, Answer<Value>),
}

/// Where the thread puts its one answer. The ring comes after it.
pub(super) struct Answer<T> {
    tx: Sender<io::Result<T>>,
    ring: Arc<OnceLock<Ring>>,
}
impl<T> Answer<T> {
    /// False: nobody waits for it any more.
    pub fn send(&self, answer: io::Result<T>) -> bool {
        let sent = self.tx.send(answer).is_ok();
        if let Some(ring) = self.ring.get() {
            ring();
        }
        sent
    }
}

/// What the owner knows of the files since its last complete listing.
#[derive(Default)]
pub(in crate::assembly) struct Asked {
    /// Its count of changes, when the same count means the same files.
    pub changes: Option<u64>,
    /// The edits, as a local JS session is told them.
    pub edits: Vec<InvalidatedPath>,
}

pub(super) struct Job {
    pub files: Vec<TestFileRef>,
    pub logs: PathBuf,
    pub run_id: String,
    pub timeout: u64,
    /// None: no grant names one, so each file may have its own.
    pub workers: Option<usize>,
    pub cancel: Arc<AtomicBool>,
}
impl Job {
    /// The processes it may have at once.
    pub fn width(&self) -> usize {
        self.workers.unwrap_or(self.files.len())
    }
    pub fn pool<U>(&self) -> ProcessPoolOptions<'_, U> {
        ProcessPoolOptions {
            timeout_ms: Some(self.timeout),
            concurrency: Some(self.width()),
            cancel: Some(&self.cancel),
            kill_grace_ms: 250,
            ..Default::default()
        }
    }
}

pub(in crate::assembly) struct Reply<T> {
    pub(super) rx: Receiver<io::Result<T>>,
    pub(super) started: Instant,
    pub(super) budget: Duration,
    /// Of a lane: the budget does not count while one of them is open.
    pub(super) calls: OpenCalls,
}
impl<T> Reply<T> {
    pub fn new(rx: Receiver<io::Result<T>>, budget: Duration) -> Self {
        let started = Instant::now();
        Self {
            rx,
            started,
            budget,
            calls: OpenCalls::default(),
        }
    }
    pub fn of_lane(mut self, calls: &OpenCalls) -> Self {
        self.calls = calls.clone();
        self
    }
    pub fn try_take(&self) -> Option<Result<T, ClientError>> {
        Some(match self.rx.try_recv() {
            Ok(v) => v.map_err(Into::into),
            Err(TryRecvError::Disconnected) => Err(ClientError::Closed),
            Err(TryRecvError::Empty) if self.calls.idle(self.started) < self.budget => return None,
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
    thread: Option<JoinHandle<()>>,
    done: Receiver<io::Result<()>>,
    reap_group: bool,
    /// A run is still at work in the process that this one ends.
    pub(in crate::assembly) runs: bool,
    /// It ends the process of a group. No group starts another one before it
    /// has gone, or before this moment.
    pub(in crate::assembly) fence: Option<u64>,
    writers: Vec<PathBuf>,
    logs: Vec<logs::RunLogs>,
    /// Of every run that has not ended.
    cancels: Vec<Weak<AtomicBool>>,
    stop: Arc<AtomicBool>,
    /// The thread holds the other side until it ends.
    end: UnixStream,
    ring: Arc<OnceLock<Ring>>,
}
impl Worker {
    pub(super) fn start(
        serve: impl FnOnce(Receiver<Request>, Arc<AtomicBool>) -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::<AtomicBool>::default();
        let token = stop.clone();
        let (finished, done) = mpsc::channel();
        let (end, held) = UnixStream::pair()?;
        let thread = thread::Builder::new()
            .name("native runner".into())
            .spawn(move || {
                let _held = held;
                let _ = finished.send(serve(rx, token));
            })?;
        Ok(Self {
            tx: Some(tx),
            thread: Some(thread),
            done,
            reap_group: false,
            runs: false,
            fence: None,
            writers: vec![],
            logs: vec![],
            cancels: vec![],
            stop,
            end,
            ring: Arc::default(),
        })
    }
    /// Only the first one counts.
    pub(super) fn on_answer(&self, ring: Ring) {
        let _ = self.ring.set(ring);
    }
    fn send<T>(
        &self,
        budget: Duration,
        request: impl FnOnce(Answer<T>) -> Request,
    ) -> Result<Reply<T>, ClientError> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .as_ref()
            .unwrap()
            .send(request(Answer {
                tx,
                ring: self.ring.clone(),
            }))
            .map_err(|_| ClientError::Closed)?;
        Ok(Reply::new(rx, budget))
    }
    pub fn discover(
        &self,
        budget: Duration,
        asked: Asked,
    ) -> Result<Reply<Discovery>, ClientError> {
        self.send(budget, |tx| Request::Discover(asked, tx))
    }
    pub(super) fn run(
        &mut self,
        files: &[TestFileRef],
        options: Value,
        budget: Duration,
    ) -> Result<Run, ClientError> {
        let cancel = Arc::<AtomicBool>::default();
        self.cancels.retain(|c| c.strong_count() > 0);
        self.cancels.push(Arc::downgrade(&cancel));
        let job = Job {
            files: files.to_vec(),
            run_id: options["runId"].as_str().unwrap().into(),
            logs: options["logDir"].as_str().unwrap().into(),
            timeout: options["timeoutMs"].as_i64().unwrap_or(3_600_000) as u64,
            workers: options["workers"].as_i64().map(|n| n as usize),
            cancel: cancel.clone(),
        };
        Ok(Run::Native(
            self.send(budget, |tx| Request::Run(job, tx))?,
            cancel,
        ))
    }
    pub(super) fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        for cancel in self.cancels.iter().filter_map(Weak::upgrade) {
            cancel.store(true, Ordering::Release);
        }
        self.tx.take();
    }
    pub(in crate::assembly) fn finished(&self) -> bool {
        self.thread.as_ref().unwrap().is_finished()
    }
    /// Readable when `finished` answers, or is just about to.
    pub(in crate::assembly) fn ended(&self) -> BorrowedFd<'_> {
        self.end.as_fd()
    }
    fn collect(&mut self) -> io::Result<()> {
        let result = self
            .done
            .try_recv()
            .unwrap_or_else(|_| Err(io::Error::other("native runner panicked")));
        self.logs
            .drain(..)
            .fold(result, |all, logs| all.and(logs.cleanup()))
    }
    fn join(&mut self) -> io::Result<()> {
        self.stop();
        let _ = self.thread.take().unwrap().join();
        self.collect()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if self.thread.is_some()
            && let Err(e) = self.join()
        {
            eprintln!("native runner cleanup failed: {e}");
        }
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
    let (host, project) = (&host, &project);
    thread::scope(|runs| {
        for request in rx {
            match request {
                Request::Discover(_, tx) => {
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
                // A listing goes on beside the command.
                Request::Run(job, tx) => {
                    runs.spawn(move || {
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
                    });
                }
            }
        }
    });
    Ok(())
}
