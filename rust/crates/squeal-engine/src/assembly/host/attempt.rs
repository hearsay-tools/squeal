//! One retry of a failed runner (003-52). It starts a session, lists it and
//! hands it over, or says why not. The owner loop only polls.
use super::*;
use squeal_remote::machine_share::ListingRetry;
use std::{sync::mpsc, time::Instant};

pub(in crate::assembly) enum Polled {
    Pending(Attempt),
    Listed(Host),
    /// Why, and the worker that must end before the next attempt.
    Failed(String, Worker),
}

pub(in crate::assembly) enum Attempt {
    Js(Worker, mpsc::Receiver<std::result::Result<Host, String>>),
    Native(Box<Host>, Reply<Discovery>),
    Routed(Box<Routed>, remote::Discovery, Option<Arc<ListingRetry>>),
}

impl Attempt {
    pub(in crate::assembly) fn js(
        launch: squeal_wire::Launch,
        kind: HostRunner,
        options: Value,
        policy: Value,
        budget: Duration,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let worker = Worker::start(move |_, stop| {
            let host = list(launch, kind, options, policy, budget, &stop);
            // A failure is the attempt's answer, never this thread's error.
            // An abandoned session drops here with its channel.
            let _ = tx.send(host.map_err(|e| e.to_string()));
            Ok(())
        })?;
        Ok(Self::Js(worker, rx))
    }
    pub(in crate::assembly) fn native(host: Host, budget: Duration) -> io::Result<Self> {
        let (Host::Pytest(worker) | Host::Process(worker) | Host::Container(worker)) = &host else {
            unreachable!()
        };
        let reply = worker
            .discover(budget, worker::Asked::default())
            .map_err(io::Error::other)?;
        Ok(Self::Native(Box::new(host), reply))
    }
    pub(in crate::assembly) fn routed(
        host: Box<Routed>,
        remote: &remote::Remote,
        budget: Duration,
        retry: Option<Arc<ListingRetry>>,
    ) -> io::Result<Self> {
        let none = (None, scan::Moment::default());
        let reply = remote::Discovery::submit(&host, &[], none, None, None, remote, budget)
            .map_err(io::Error::other)?;
        Ok(Self::Routed(host, reply, retry))
    }
    pub(in crate::assembly) fn poll(self, listing: &Listing, ledger: &Ledger) -> Polled {
        match self {
            Self::Js(worker, rx) => match rx.try_recv() {
                Ok(Ok(host)) => Polled::Listed(host),
                Ok(Err(why)) => Polled::Failed(why, worker),
                Err(mpsc::TryRecvError::Empty) => Polled::Pending(Self::Js(worker, rx)),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Polled::Failed("its retry stopped".into(), worker)
                }
            },
            Self::Routed(host, reply, retry) => match reply.try_take() {
                None => Polled::Pending(Self::Routed(host, reply, retry)),
                Some(Ok(_))
                    if matches!(host.activate(listing, ledger), std::task::Poll::Ready(true)) =>
                {
                    Polled::Listed(Host::Routed(host))
                }
                Some(Ok(_)) => Polled::Failed(
                    "the worktree changed during the remote listing".into(),
                    Self::Routed(host, reply, retry).stop(),
                ),
                Some(Err((e, _))) => {
                    Polled::Failed(e.to_string(), Self::Routed(host, reply, retry).stop())
                }
            },
            Self::Native(host, reply) => match reply.try_take() {
                None => Polled::Pending(Self::Native(host, reply)),
                Some(Ok(_)) => Polled::Listed(*host),
                Some(Err(e)) => {
                    let why = e.to_string();
                    Polled::Failed(why, Self::Native(host, reply).stop())
                }
            },
        }
    }
    pub(in crate::assembly) fn stop(self) -> Worker {
        let mut worker = match self {
            Self::Js(worker, _) => worker,
            Self::Routed(host, _, _) => {
                drop(host.tx);
                host.worker
            }
            Self::Native(host, _) => match *host {
                Host::Pytest(w) | Host::Process(w) | Host::Container(w) => w,
                _ => unreachable!(),
            },
        };
        worker.stop();
        worker
    }
}

fn list(
    launch: squeal_wire::Launch,
    kind: HostRunner,
    options: Value,
    policy: Value,
    budget: Duration,
    stop: &AtomicBool,
) -> std::result::Result<Host, ClientError> {
    let client =
        squeal_wire::Client::start_interruptible(launch, kind, options, policy, budget, stop)?;
    let mut session = Session::from(client);
    let files = session.test_files(budget)?;
    answer(files, stop)?;
    let environments = session.environment(budget)?;
    if answer(environments, stop)?
        .iter()
        .any(|e| e.runner.runner_version == "unavailable")
    {
        return Err(ClientError::Invalid("the runner is unavailable".into()));
    }
    Ok(Host::Js(Box::new(session)))
}

fn answer<T>(mut call: Pending<T>, stop: &AtomicBool) -> std::result::Result<T, ClientError> {
    let end = call.deadline();
    loop {
        if let Some(result) = call.try_take() {
            return result;
        }
        if stop.load(Ordering::Acquire) || Instant::now() > end + Duration::from_secs(2) {
            return Err(ClientError::Closed);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
