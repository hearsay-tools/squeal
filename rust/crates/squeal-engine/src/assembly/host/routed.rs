//! Keep the blocking adapter (including planning and fallback) on its own worker.
//! Planning calls queue there. Runs do not: each has a thread beside them, as
//! in the stable, whose adapters and lanes take a listing call during a run.
use super::*;
use crate::assembly::remote::Remote;
use squeal_remote::{
    connect::{Error, OpenCalls, Result},
    daemon_lane::{LaneSpec, Runner},
    lane::{Adapter, RunRequest, TierSizer},
    machine_share::{ListingRetry, ListingScope},
    settings::RemoteTier,
};
use squeal_wire::{Client, Event, HostValues, Launch, Method, Notice};
use std::sync::{Mutex, OnceLock, atomic::AtomicI64, mpsc};
use std::time::Instant;

mod local;
mod native;
mod permit;
mod width;
use local::{DispatchEvidence, Dispatches, Local};
pub(in crate::assembly) use native::{Native, PeerInstall};
use permit::{ReturnPermit, Staged};
use width::Widths;
pub(in crate::assembly) use width::limits;

type Pass = Arc<dyn Fn(&Remote, &str) -> io::Result<Host> + Send + Sync>;
type Call = Box<dyn FnOnce(&Runner, Arc<AtomicBool>) + Send>;
pub(super) enum Task {
    Plan(Call),
    Run(Call),
}
pub(in crate::assembly) struct Routed {
    pub runner: Arc<Runner>,
    pub retry: ListingScope,
    // Close the channel before Worker::drop joins, including on an unwind.
    pub(super) tx: mpsc::Sender<Task>,
    pub worker: Worker,
    pub identity: Identity,
    pub pid: Arc<AtomicI64>,
    pub events: mpsc::Receiver<Event>,
    /// Of `Host::omitted`, with -1 for None. It belongs to the last list:
    /// whichever host answered `testFiles` sets it, and no other call.
    pub omitted: Arc<AtomicI64>,
    pub native: Option<Arc<Native>>,
    evidence: Arc<Dispatches>,
    inputs: Arc<Mutex<crate::assembly::remote::Inputs>>,
    env: Arc<WorktreeEnv>,
    pass: Option<Pass>,
    owned: bool,
    handoff: Option<squeal_scheduler::capacity::Handoff>,
    staged: Staged,
    widths: Widths,
    /// The messages to its machine that have no answer yet.
    pub open_calls: OpenCalls,
    /// Called after each answer of its thread.
    ring: Arc<OnceLock<squeal_wire::Ring>>,
}
impl Routed {
    pub(in crate::assembly) fn start(
        reg: &Registration,
        launch: Launch,
        kind: HostRunner,
        options: Value,
        policy: Value,
        remote: &Remote,
        retry: Option<&Arc<ListingRetry>>,
    ) -> io::Result<Host> {
        let pid = Arc::new(AtomicI64::new(std::process::id().into()));
        let (send, events) = mpsc::channel();
        let omitted = Arc::<AtomicI64>::default();
        let evidence = Arc::<Dispatches>::default();
        let widths = Widths::default();
        let local = Arc::new(Local {
            evidence: Arc::clone(&evidence),
            client: Mutex::default(),
            launch: Arc::new(launch),
            kind,
            options: options.clone(),
            policy: policy.clone(),
            machine: remote.machine.lock().unwrap().clone(),
            said: remote.said.clone(),
            pid: pid.clone(),
            call: reg.call_timeout,
            cancel: reg.cancel_timeout(),
            cut: reg.cut_timeout(),
            close: reg.close_timeout,
            events: send.clone(),
            omitted: omitted.clone(),
            left_out: AtomicI64::default(),
            widths: widths.clone(),
        });
        let mut spec = LaneSpec::new(
            facts::kind(kind),
            local.clone(),
            options,
            Arc::new(move || policy.clone()),
        );
        spec.retry.set(retry);
        spec.event = Arc::new(move |event| {
            let _ = send.send(event.clone());
        });
        let there = omitted.clone();
        spec.listed = Arc::new(move |values| {
            there.store(local::left_out(values), Ordering::Release);
        });
        let pass = if kind == HostRunner::Vitest {
            let mut template = spec.clone();
            template.retry = ListingScope::default();
            spec = spec.vitest(None);
            // Register once for discovery, first connect and placement, even
            // when the pool covers only pass tiers. Only instance() opens
            // an execution instance for one of those tiers.
            if let Some(tiers) = &mut spec.tiers {
                tiers.extend([RemoteTier::Group, RemoteTier::Slow]);
            }
            let pass: Pass = Arc::new(move |remote, id| {
                let (send, events) = mpsc::channel();
                let here = local.separate(send.clone());
                let mut spec = template.clone().vitest(Some((id, here.clone())));
                spec.open_calls = OpenCalls::default();
                spec.event = Arc::new(move |event| {
                    let _ = send.send(event.clone());
                });
                let mut pass = Self::bind(
                    remote,
                    spec,
                    None,
                    here.evidence.clone(),
                    here.pid.clone(),
                    events,
                    here.omitted.clone(),
                )?;
                pass.widths = here.widths.clone();
                Ok(Host::Routed(Box::new(pass)))
            });
            Some(pass)
        } else {
            None
        };
        let mut host = Self::bind(remote, spec, pass, evidence, pid, events, omitted)?;
        host.widths = widths;
        Ok(Host::Routed(Box::new(host)))
    }
    fn bind(
        remote: &Remote,
        spec: LaneSpec,
        pass: Option<Pass>,
        evidence: Arc<Dispatches>,
        pid: Arc<AtomicI64>,
        events: mpsc::Receiver<Event>,
        omitted: Arc<AtomicI64>,
    ) -> io::Result<Self> {
        let identity = remote.identity.clone().unwrap();
        let owned = spec.per_pass;
        let retry = spec.retry.clone();
        let open_calls = spec.open_calls.clone();
        let runner = Arc::new(remote.handle.as_ref().unwrap().wrap(spec));
        let (tx, rx) = mpsc::channel::<Task>();
        let lane = runner.clone();
        let worker = Worker::start(move |_, stop| {
            let closed = std::thread::scope(|runs| {
                for task in rx {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let (lane, stop) = (&lane, stop.clone());
                    match task {
                        Task::Run(call) if !owned => {
                            runs.spawn(move || call(lane, stop));
                        }
                        Task::Run(call) | Task::Plan(call) => call(lane, stop),
                    }
                    if owned {
                        return true; // The one run closed its adapter before replying.
                    }
                }
                false
            });
            if closed {
                return Ok(());
            }
            lane.close().map_err(io::Error::other)
        })?;
        Ok(Self {
            runner,
            retry,
            worker,
            native: None,
            evidence,
            identity,
            pid,
            events,
            omitted,
            tx,
            pass,
            owned,
            inputs: remote.inputs.clone(),
            env: remote.environment.clone().unwrap(),
            handoff: remote.handoff.clone(),
            staged: Staged::default(),
            widths: Widths::default(),
            open_calls,
            ring: Arc::default(),
        })
    }
    /// Only the first one counts. Events do not ring.
    pub(super) fn on_answer(&self, ring: squeal_wire::Ring) {
        let _ = self.ring.set(ring);
    }
    pub(in crate::assembly) fn submit<T: Send + 'static>(
        &self,
        call: impl FnOnce(&Runner, Arc<AtomicBool>) -> io::Result<T> + Send + 'static,
    ) -> std::result::Result<mpsc::Receiver<io::Result<T>>, ClientError> {
        self.send(Task::Plan, call)
    }
    fn send<T: Send + 'static>(
        &self,
        task: impl FnOnce(Call) -> Task,
        call: impl FnOnce(&Runner, Arc<AtomicBool>) -> io::Result<T> + Send + 'static,
    ) -> std::result::Result<mpsc::Receiver<io::Result<T>>, ClientError> {
        let (tx, rx) = mpsc::channel();
        let ring = self.ring.clone();
        self.tx
            .send(task(Box::new(move |runner, stop| {
                let _ = tx.send(call(runner, stop));
                if let Some(ring) = ring.get() {
                    ring();
                }
            })))
            .map_err(|_| ClientError::Closed)?;
        Ok(rx)
    }
    pub(in crate::assembly) fn pass_owned(&self, tier: RemoteTier) -> bool {
        self.pass.is_some() && matches!(tier, RemoteTier::Group | RemoteTier::Slow)
    }
    pub(in crate::assembly) fn instance(&self, remote: &Remote, id: &str) -> io::Result<Host> {
        let host = self.pass.as_ref().unwrap()(remote, id)?;
        if let Some(ring) = self.ring.get() {
            host.on_answer(ring);
        }
        Ok(host)
    }
    /// The launch's typed local entitlement for its exact run id.
    pub(in crate::assembly) fn stage(
        &self,
        run: &str,
        tier: &squeal_scheduler::Tier,
        works: &[&squeal_scheduler::Work],
    ) {
        if self.handoff.is_some() {
            let entitlement = squeal_scheduler::capacity::Entitlement::of(tier, works);
            self.staged.put(run, entitlement);
        }
    }
    /// The local adapter's last table (032-371), for planning as `Host::Js`.
    /// None until a local start: cold remote planning stays lazy.
    pub(in crate::assembly) fn widths(&self) -> Option<Arc<Value>> {
        self.widths.table()
    }
    pub(in crate::assembly) fn retire(&self, run: &str) -> Option<Value> {
        self.staged.take(Some(run)); // A run that never left keeps no claim.
        self.evidence.end(run)?.lock().unwrap().retire()
    }
    /// For the part of the run that is here, before its cancel. A cut run gives
    /// up 2 s before the engine does, which would start the whole lane again.
    pub(in crate::assembly) fn limit(&self, run: &str, budget: Duration, cause: CancelCause) {
        const SOONER: Duration = Duration::from_secs(2);
        if let Some(evidence) = self.evidence.get(run) {
            let own = budget.saturating_sub(SOONER).max(budget.min(SOONER));
            evidence.lock().unwrap().limit(Instant::now() + own, cause);
        }
    }
    /// The selection of the native runs here, before the evidence goes.
    pub(in crate::assembly) fn ran(&self, run: &str) -> Option<Arc<str>> {
        self.evidence.ran(run)
    }
    pub(in crate::assembly) fn handoff(&self, run: &str) -> Option<bool> {
        self.evidence.end(run)?.lock().unwrap().handoff()
    }
    pub(super) fn run(
        &self,
        files: &[TestFileRef],
        options: Value,
        budget: Duration,
    ) -> std::result::Result<Run, ClientError> {
        let entitlement = self.staged.take(options["runId"].as_str());
        let permit = match (&self.handoff, entitlement) {
            (None, _) => None,
            (Some(h), Some(entitlement)) => Some(ReturnPermit(h.flight(entitlement))),
            (Some(_), None) => {
                let e = "routed dispatch without its local entitlement".to_owned();
                return Err(ClientError::Invalid(e));
            }
        };
        let evidence = self.evidence.start(options["runId"].as_str().unwrap());
        let files = files.iter().map(TestFileRef::json).collect::<Vec<_>>();
        let logs = PathBuf::from(options["logDir"].as_str().unwrap());
        let mut run = RunRequest::new(options, logs);
        let receipts = evidence.clone();
        run.delivered = Some(Arc::new(move |delivered| {
            receipts.lock().unwrap().record_delivery(delivered);
        }));
        if let Some(permit) = permit {
            run.permits = Some(Arc::new(permit));
        }
        let cancel = run.stop.clone();
        let owned = self.owned;
        let inputs = self.inputs.clone();
        let env = self.env.clone();
        let rx = self.send(Task::Run, move |r, stop| {
            run.shutdown = stop;
            let answer = if owned {
                let id = run.options["lane"].as_str().unwrap_or("pass");
                let answer = after_run(&evidence, r.run(&files, &run), || {
                    if let Err(e) = r.close() {
                        eprintln!("closing Vitest {id}: {e}");
                    }
                });
                // An isolated pass crash alone does not lose the fast adapter.
                match answer {
                    Ok(report) => Ok(report),
                    // A synthetic crash must not displace a completed leg.
                    Err(e)
                        if run.cancelled()
                            || run.stopping()
                            || evidence.lock().unwrap().has_legs() =>
                    {
                        Err(e)
                    }
                    Err(e) => Ok(object! {
                        "end"=>"crashed", "durationMs"=>0, "failure"=>format!("Vitest {id}: {e}"),
                        "completedFiles"=>squeal_json::array![], "results"=>squeal_json::array![],
                        "fileErrors"=>squeal_json::array![],
                    }),
                }
            } else {
                after_run(&evidence, r.run(&files, &run), || {})
            }
            .map_err(io::Error::other)?;
            crate::assembly::remote::Inputs::filtered(
                &inputs,
                &env,
                answer,
                run.options["runId"].as_js_str().unwrap(),
            )
        })?;
        let reply = Reply::new(rx, budget);
        Ok(Run::Native(reply, cancel))
    }
}

// Neither teardown nor filtering owns the only copy of a lane answer.
fn after_run(
    evidence: &Mutex<DispatchEvidence>,
    answer: Result<Value>,
    close: impl FnOnce(),
) -> Result<Value> {
    if let Ok(report) = &answer {
        evidence.lock().unwrap().complete(report);
    }
    close();
    answer
}

#[cfg(test)]
mod tests;
