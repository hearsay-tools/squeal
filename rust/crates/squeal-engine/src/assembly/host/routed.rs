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
use local::{DispatchEvidence, Local};
pub(in crate::assembly) use native::{Native, PeerInstall};

struct ReturnPermit(squeal_scheduler::capacity::Permit);
impl Permits for ReturnPermit {
    fn away(&self) {
        self.0.away()
    }
    fn back(&self, run: &RunRequest) -> Option<usize> {
        let want = run.options["workers"].as_i64()? as usize;
        while !run.cancelled() && !run.stopping() {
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
    evidence: Arc<Mutex<DispatchEvidence>>,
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
        let evidence = Arc::default();
        let local = Arc::new(Local {
            evidence: Arc::clone(&evidence),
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
        let host = Self::bind(remote, spec, pass, evidence, pid, events, omitted)?;
        Ok(Host::Routed(Box::new(host)))
    }
    fn bind(
        remote: &Remote,
        spec: LaneSpec,
        pass: Option<Pass>,
        evidence: Arc<Mutex<DispatchEvidence>>,
        pid: Arc<AtomicI64>,
        events: mpsc::Receiver<Event>,
        omitted: Arc<AtomicI64>,
    ) -> io::Result<Self> {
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
        Ok(Self {
            runner,
            worker,
            native: None,
            evidence,
            identity,
            pid,
            events,
            omitted,
            tx,
            pass,
            inputs: remote.inputs.clone(),
            env: remote.environment.clone().unwrap(),
            handoff: remote.handoff.clone(),
        })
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
    pub(in crate::assembly) fn retire(&self) -> Option<Value> {
        self.evidence.lock().unwrap().retire()
    }
    pub(in crate::assembly) fn handoff(&self) -> Option<bool> {
        self.evidence.lock().unwrap().handoff()
    }
    pub(super) fn run(
        &self,
        files: &[TestFileRef],
        options: Value,
        budget: Duration,
    ) -> std::result::Result<Run, ClientError> {
        // One dispatch at a time, including separate Vitest pass adapters.
        let evidence = self.evidence.clone();
        *evidence.lock().unwrap() = DispatchEvidence::start();
        let files = files.iter().map(TestFileRef::json).collect::<Vec<_>>();
        let logs = PathBuf::from(options["logDir"].as_str().unwrap());
        let mut run = RunRequest::new(options, logs);
        let receipts = evidence.clone();
        run.delivered = Some(Arc::new(move |delivered| {
            receipts.lock().unwrap().record_delivery(delivered);
        }));
        if let Some(h) = &self.handoff {
            run.permits = Some(Arc::new(ReturnPermit(h.flight())));
        }
        let cancel = run.stop.clone();
        let pass = self.pass.clone();
        let inputs = self.inputs.clone();
        let env = self.env.clone();
        let reply = self.submit(budget, move |r, stop| {
            run.shutdown = stop;
            let answer = if let (Some(create), Some(id)) = (pass, run.options["lane"].as_str())
                && ["slow:", "group:", "beside:"]
                    .iter()
                    .any(|prefix| id.starts_with(prefix))
            {
                let owned = create(id);
                let answer = after_run(&evidence, owned.run(&files, &run), || {
                    if let Err(e) = owned.close() {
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
            crate::assembly::remote::Inputs::filtered(&inputs, &env, answer)
        })?;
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
mod tests {
    use super::*;
    use squeal_json::array;
    use squeal_wire::{BUNDLE_VERSION, MARKER, RUNNER_HOST_PROTOCOL};
    use std::{fs, os::unix::fs::PermissionsExt};

    // Close is a barrier: the pump has routed both run replies, but the
    // worker has not polled the second one. No sleeps or Node required.
    #[test]
    fn retirement_drains_current_alongside_the_previous_leg() {
        let dir = std::env::temp_dir().join(format!("squeal-legs-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let program = dir.join("peer");
        let started = object! {
            "protocol"=>RUNNER_HOST_PROTOCOL, "version"=>BUNDLE_VERSION,
            "host"=>object! {"pid"=>123,"nodeVersion"=>"v26","platform"=>"linux","arch"=>"x64"},
            "adapter"=>object! {"name"=>"node:test","adapterVersion"=>"1","focuses"=>false,"members"=>array![]},
            "values"=>object! {"omittedTestFiles"=>0,"widths"=>Value::Null},
        };
        let mut script = String::from("#!/bin/sh\n");
        let leg = |p: &str| object! {"end"=>"completed","durationMs"=>1,"completedFiles"=>array![p],"results"=>array![],"fileErrors"=>array![],"failure"=>Value::Null};
        for (id, reply) in (1_i64..).zip([started, leg("a"), leg("b"), Value::Null]) {
            let frame = object! {"id"=>id, "r"=>reply};
            script.push_str(&format!("read -r line; printf '%s\\n' '{MARKER}{frame}'\n"));
        }
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        let launch = Launch {
            program,
            cli: dir.clone(),
            cwd: dir.clone(),
            temp: dir.clone(),
            env: Default::default(),
        };
        let wait = Duration::from_secs(5);
        let mut client =
            Client::start(launch, HostRunner::NodeTest, object! {}, object! {}, wait).unwrap();
        let a = client.run_pending(array![], object! {}, wait).unwrap();
        let b = client.run_pending(array![], object! {}, wait).unwrap();
        client.close(wait).unwrap();
        fs::remove_dir_all(dir).unwrap();
        let mut state = DispatchEvidence::start();
        state.begin().unwrap();
        state.current = Some(a);
        assert_eq!(state.poll().unwrap(), Some(&leg("a")));
        state.begin().unwrap();
        state.current = Some(b);
        assert_eq!(state.retire().unwrap()["completedFiles"], array!["a", "b"]);
    }
}
