//! Keep the blocking adapter (including planning and fallback) on its own worker.
use super::*;
use crate::assembly::remote::Remote;
use squeal_remote::{
    connect::{Error, Result},
    daemon_lane::{LaneSpec, Runner},
    lane::{Adapter, Permits, RunRequest},
    settings::{REMOTE_RUNNERS, RemoteTier},
};
use squeal_wire::{Client, Event, Launch, Method, Notice};
use std::sync::{Mutex, atomic::AtomicI64, mpsc};
use std::time::Instant;

mod local;
mod native;
use local::{Local, LocalRun};
pub(in crate::assembly) use native::{Native, PeerInstall};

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

type Pass = Arc<dyn Fn(&str) -> Runner + Send + Sync>;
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
    pub native: Option<Arc<Native>>,
    local: Option<Arc<Mutex<LocalRun>>>,
    inputs: Arc<Mutex<crate::assembly::remote::Inputs>>,
    env: Arc<WorktreeEnv>,
    pass: Option<Pass>,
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
        let pid = Arc::new(AtomicI64::new(std::process::id().into()));
        let (send, events) = mpsc::channel();
        let omitted = Arc::<AtomicI64>::default();
        let terminal = Arc::default();
        let local = Arc::new(Local {
            terminal: Arc::clone(&terminal),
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
        let mut spec = LaneSpec::new(
            runner,
            local.clone(),
            options,
            Arc::new(move || policy.clone()),
        );
        spec.event = Arc::new(move |event| {
            let _ = send.send(event.clone());
        });
        let shared = remote.handle.as_ref().unwrap();
        let pass = if kind == HostRunner::Vitest {
            let template = spec.clone();
            let machine = shared.clone();
            spec = spec.vitest(None);
            // Register once for discovery, first connect and placement, even
            // when the pool covers only pass tiers. Only run() below opens
            // an execution instance for one of those tiers.
            if let Some(tiers) = &mut spec.tiers {
                tiers.extend([RemoteTier::Group, RemoteTier::Slow]);
            }
            let pass: Pass = Arc::new(move |id| {
                machine.wrap(template.clone().vitest(Some((id, local.separate()))))
            });
            Some(pass)
        } else {
            None
        };
        let mut host = Self::bind(remote, spec, pass, None, pid, events, omitted)?;
        if let Host::Routed(r) = &mut host {
            r.local = Some(terminal);
        }
        Ok(host)
    }
    fn bind(
        remote: &Remote,
        spec: LaneSpec,
        pass: Option<Pass>,
        native: Option<Arc<Native>>,
        pid: Arc<AtomicI64>,
        events: mpsc::Receiver<Event>,
        omitted: Arc<AtomicI64>,
    ) -> io::Result<Host> {
        let identity = remote.identity.clone().unwrap();
        let runner = Arc::new(remote.handle.as_ref().unwrap().wrap(spec));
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
            native,
            local: None,
            identity,
            pid,
            events,
            omitted,
            tx,
            pass,
            inputs: remote.inputs.clone(),
            env: remote.environment.clone().unwrap(),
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
    pub(in crate::assembly) fn pass_owned(&self, tier: RemoteTier) -> bool {
        self.pass.is_some() && matches!(tier, RemoteTier::Group | RemoteTier::Slow)
    }
    pub(in crate::assembly) fn lost_local_report(&self) -> Option<Value> {
        self.local.as_ref()?.lock().unwrap().retire()
    }
    pub(in crate::assembly) fn local_delivery(&self) -> Option<bool> {
        self.local.as_ref()?.lock().unwrap().delivered()
    }
    pub(super) fn run(
        &self,
        files: &[TestFileRef],
        options: Value,
        budget: Duration,
    ) -> std::result::Result<Run, ClientError> {
        // One dispatch at a time, including separate Vitest pass adapters.
        if let Some(local) = &self.local {
            *local.lock().unwrap() = LocalRun::Idle;
        }
        let files = files.iter().map(TestFileRef::json).collect::<Vec<_>>();
        let logs = PathBuf::from(options["logDir"].as_str().unwrap());
        let mut run = RunRequest::new(options, logs);
        if let Some(h) = &self.handoff {
            run.permits = Some(Arc::new(ReturnPermit(h.flight())));
        }
        let cancel = run.cancel.clone();
        let pass = self.pass.clone();
        let inputs = self.inputs.clone();
        let env = self.env.clone();
        let reply = self.submit(budget, move |r, stop| {
            run.stop = stop;
            let answer = if let (Some(create), Some(id)) = (pass, run.options["lane"].as_str())
                && ["slow:", "group:", "beside:"]
                    .iter()
                    .any(|prefix| id.starts_with(prefix))
            {
                let owned = create(id);
                let answer = owned.run(&files, &run);
                let close = owned.close();
                if let Err(e) = close {
                    eprintln!("closing Vitest {id}: {e}");
                }
                // This worker belongs to the fast adapter. A failed, already
                // closed pass is a terminal result, not a loss of that adapter.
                match answer {
                    Ok(report) => Ok(report),
                    // On cancellation the local terminal slot, not a synthetic
                    // pass crash, owns the evidence for the loss path.
                    Err(e) if run.cancelled() => Err(e),
                    Err(e) => Ok(object! {
                        "end"=>"crashed", "durationMs"=>0, "failure"=>format!("Vitest {id}: {e}"),
                        "completedFiles"=>squeal_json::array![], "results"=>squeal_json::array![],
                        "fileErrors"=>squeal_json::array![],
                    }),
                }
            } else {
                r.run(&files, &run)
            }
            .map_err(io::Error::other)?;
            crate::assembly::remote::Inputs::filtered(&inputs, &env, answer)
        })?;
        Ok(Run::Native(reply, cancel))
    }
}
