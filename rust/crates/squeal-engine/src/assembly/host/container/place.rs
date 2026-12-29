//! The one container of a project, on the thread that alone checks it, starts it
//! and closes it. Runs go on beside each other and beside a listing, as they do
//! outside a container (032-982). One that ends its container ends it for the
//! others too: they are listed and run again, and nothing that they said counts.
use super::*;
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError},
    thread::{self, Scope},
};
use worker::{Answer, Asked};

/// How often an open run is looked at.
const POLL: Duration = Duration::from_millis(1);

pub(super) struct Placed<'a> {
    target: &'a Target,
    tree: &'a Arc<WorktreeEnv>,
    dir: &'a Path,
    runner: ContainerRunner<'a>,
    selected: Option<Arc<Selection>>,
    listed: discover::Listed,
}

/// A run that has not ended.
struct Open {
    job: Arc<Job>,
    selected: Arc<Selection>,
    logs: RunLogs,
    how: How,
    tx: Answer<Value>,
}
enum How {
    /// With commands of its own, on another thread.
    Beside(Receiver<Ended>),
    /// By the runner host that stays.
    Asked(Box<js::Asked>),
}
type Begun = Result<How, Value>;

impl<'a> Placed<'a> {
    pub fn new(
        target: &'a Target,
        tree: &'a Arc<WorktreeEnv>,
        dir: &'a Path,
        runner: ContainerRunner<'a>,
    ) -> Self {
        Self {
            target,
            tree,
            dir,
            runner,
            selected: None,
            listed: discover::Listed::default(),
        }
    }

    /// Until nobody asks any more and each run ended.
    pub fn serve(mut self, rx: &Receiver<Request>) -> io::Result<()> {
        thread::scope(|threads| self.answer(threads, rx));
        self.runner.close().map_err(refused)
    }

    fn answer<'s>(&mut self, threads: &'s Scope<'s, 'a>, rx: &Receiver<Request>) {
        let mut open: Vec<Open> = vec![];
        loop {
            let request = if open.is_empty() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(POLL)
            };
            match request {
                Ok(Request::Discover(asked, tx)) => {
                    tx.send(self.discover(&asked));
                }
                Ok(Request::Run(job, tx)) => {
                    let idle = open.is_empty();
                    match self.begin(threads, job, idle, tx) {
                        Ok(run) => open.push(run),
                        Err((tx, ended)) => {
                            tx.send(ended);
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => (),
                Err(RecvTimeoutError::Disconnected) if open.is_empty() => return,
                Err(RecvTimeoutError::Disconnected) => thread::sleep(POLL),
            }
            for mut run in std::mem::take(&mut open) {
                match self.poll(threads, &mut run) {
                    Ok(None) => open.push(run),
                    ended => {
                        if self.target.kind != HostRunner::Pytest
                            && let Err(e) = run.logs.stage(&run.job.logs)
                        {
                            eprintln!(
                                "squeal: saving the container log for {}: {e}",
                                run.job.run_id
                            );
                        }
                        let cleaned = run.logs.cleanup_with_bytecode();
                        let ended = cleaned.and(ended).map(Option::unwrap);
                        run.tx.send(ended.and_then(|v| self.target.here(v)));
                    }
                }
            }
        }
    }

    fn discover(&mut self, asked: &Asked) -> io::Result<Discovery> {
        let (mut discovery, ready) = self.target.discover(
            self.tree,
            &mut self.runner,
            self.dir,
            asked,
            &mut self.listed,
        )?;
        let admission = self
            .runner
            .admission()
            .ok_or_else(|| io::Error::other("missing container admission"))?;
        discovery.admission = Some(Arc::new(Admission::Container(
            self.tree.clone(),
            admission,
            ready.pytest.clone(),
            self.listed.number(),
        )));
        discovery.remark = self.listed.remark(self.target);
        self.selected = Some(Arc::new(ready));
        Ok(discovery)
    }

    /// In the container that the last listing selected.
    fn begin<'s>(
        &mut self,
        threads: &'s Scope<'s, 'a>,
        job: Job,
        idle: bool,
        tx: Answer<Value>,
    ) -> Result<Open, (Answer<Value>, io::Result<Value>)> {
        let logs = match RunLogs::create(&self.dir.join("logs")) {
            Ok(logs) => logs,
            Err(e) => return Err((tx, Err(e))),
        };
        let (job, selected) = (Arc::new(job), self.selected.clone().unwrap());
        // A check that is cancelled costs the container, and the other runs.
        let stop = if idle { &job.cancel } else { &self.target.stop };
        let how = if self.target.kind == HostRunner::Pytest {
            self.pytest(threads, &job, &selected, (idle, stop), &logs.path)
        } else {
            let mut place = self.listed.place(self.tree, &mut self.runner, self.dir);
            match (place.1).ask(
                self.target,
                &mut place.0,
                &selected.ready,
                &logs.path,
                &job,
                stop,
            ) {
                Ok(js::Turn::Asked(asked)) => Ok(Ok(How::Asked(asked))),
                Ok(js::Turn::Report(value)) => Ok(Err(value)),
                Ok(js::Turn::Lost) => self.own_host(threads, &job, &selected, stop, &logs.path),
                Err(e) => Err(e),
            }
        };
        let ended = match how {
            Ok(Ok(how)) => {
                return Ok(Open {
                    job,
                    selected,
                    logs,
                    how,
                    tx,
                });
            }
            Ok(Err(value)) => self.target.here(value),
            Err(e) => Err(e),
        };
        let cleaned = logs.cleanup_with_bytecode();
        Err((tx, cleaned.and(ended)))
    }

    fn pytest<'s>(
        &mut self,
        threads: &'s Scope<'s, 'a>,
        job: &Arc<Job>,
        selected: &Selection,
        (idle, stop): (bool, &AtomicBool),
        logs: &Path,
    ) -> io::Result<Begun> {
        let project = &self.target.project;
        let command = pytest::command(self.tree, &python::project(project)?)?;
        // Here the container and its packages are compared with the listing.
        let beside = match self.runner.beside(&command, Some(stop)) {
            Ok(beside) => beside,
            Err(e) => return not_run(e, job).map(Err),
        };
        let place = (&**self.tree, self.dir);
        let run = pytest::Run::new(place, beside, selected, (project, idle), logs, job.clone())?;
        Ok(Ok(on_thread(threads, move || run.finish())))
    }

    /// The files get a runner host of their own.
    fn own_host<'s>(
        &mut self,
        threads: &'s Scope<'s, 'a>,
        job: &Arc<Job>,
        selected: &Arc<Selection>,
        stop: &AtomicBool,
        logs: &Path,
    ) -> io::Result<Begun> {
        let beside = match self.runner.beside("node", Some(stop)) {
            Ok(beside) => beside,
            Err(e) => return not_run(e, job).map(Err),
        };
        let (target, tree) = (self.target, self.tree);
        let (job, selected, logs) = (job.clone(), selected.clone(), logs.to_owned());
        Ok(Ok(on_thread(threads, move || {
            target.js_run(tree, beside, &selected.ready, &logs, &job)
        })))
    }

    fn poll<'s>(
        &mut self,
        threads: &'s Scope<'s, 'a>,
        run: &mut Open,
    ) -> io::Result<Option<Value>> {
        match &mut run.how {
            How::Beside(rx) => match rx.try_recv() {
                Err(TryRecvError::Empty) => Ok(None),
                Err(TryRecvError::Disconnected) => {
                    Err(io::Error::other("the run in the container panicked"))
                }
                Ok(ended) => self.judge(ended, &run.job).map(Some),
            },
            How::Asked(asked) => {
                let mut place = self.listed.place(self.tree, &mut self.runner, self.dir);
                match (place.1).poll(self.target, &mut place.0, asked, &run.job)? {
                    None => Ok(None),
                    Some(js::Turn::Report(value)) => Ok(Some(value)),
                    Some(_) => {
                        // The lost one has begun to write in its folder.
                        let fresh = RunLogs::create(&self.dir.join("logs"))?;
                        std::mem::replace(&mut run.logs, fresh).cleanup_with_bytecode()?;
                        let (logs, stop) = (&run.logs.path, &self.target.stop);
                        let begun = self.own_host(threads, &run.job, &run.selected, stop, logs)?;
                        begun.map_or_else(
                            |value| Ok(Some(value)),
                            |how| {
                                run.how = how;
                                Ok(None)
                            },
                        )
                    }
                }
            }
        }
    }

    fn judge(&mut self, ended: Ended, job: &Job) -> io::Result<Value> {
        if self.runner.holds(&ended.ready) {
            // Killing the Docker client ends nothing in the container.
            if ended.lost {
                self.runner.close().map_err(refused)?;
            }
            for cut in &ended.cut {
                self.runner.end(cut).map_err(refused)?;
            }
            return ended.report;
        }
        // It was closed under these commands, for another run or a listing.
        if job.cancel.load(Ordering::Acquire) {
            return Ok(report::Report::default().finish());
        }
        Ok(report::Report::rekey(
            &job.files,
            "the container was replaced during the run".into(),
        ))
    }
}

fn on_thread<'s>(threads: &'s Scope<'s, '_>, work: impl FnOnce() -> Ended + Send + 's) -> How {
    let (tx, rx) = mpsc::channel();
    threads.spawn(move || {
        let _ = tx.send(work());
    });
    How::Beside(rx)
}
