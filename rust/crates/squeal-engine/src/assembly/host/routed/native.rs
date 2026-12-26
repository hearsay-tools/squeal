//! Translate the lane's local calls to the existing native worker. Discovery
//! and execution share its verified Python install; transport Node is not it.
use super::*;
use squeal_remote::{daemon_lane::DaemonRemote, settings::RemoteRunner};
use std::sync::Weak;

pub(in crate::assembly) struct Native {
    worker: Mutex<Worker>,
    evidence: Arc<Dispatches>,
    current: Mutex<Option<Arc<Discovery>>>,
    planned: Mutex<Option<Arc<Discovery>>>,
    probe: LaneSpec,
    pub(in crate::assembly) selected: Mutex<Option<String>>,
    timeout: Duration,
}
impl Routed {
    pub(in crate::assembly) fn python(
        reg: &Registration,
        project: Value,
        policy: Value,
        remote: &Remote,
        nice: u8,
        retry: Option<&Arc<ListingRetry>>,
    ) -> io::Result<Host> {
        let Host::Pytest(worker) = Host::native(reg, Spec::Pytest(project.clone()), &policy, nice)?
        else {
            unreachable!()
        };
        let options = object! {"childEnv"=>object!{},"process"=>object!{"project"=>project,"tempDir"=>text(reg.env.temp())?}};
        let mut spec = LaneSpec::new(
            RemoteRunner::Pytest,
            Arc::new(PeerOnly),
            options,
            Arc::new(move || policy.clone()),
        );
        spec.retry.set(retry);
        let mut probe = spec.clone();
        probe.retry = ListingScope::default();
        probe.per_pass = true;
        let native = Arc::new(Native {
            worker: Mutex::new(worker),
            evidence: Arc::default(),
            current: Mutex::default(),
            planned: Mutex::default(),
            probe,
            selected: Mutex::default(),
            timeout: reg.call_timeout,
        });
        spec.local = native.clone();
        let (send, events) = mpsc::channel();
        spec.event = Arc::new(move |event| {
            let _ = send.send(event.clone());
        });
        let mut host = Self::bind(
            remote,
            spec,
            None,
            native.evidence.clone(),
            Arc::new(AtomicI64::new(std::process::id().into())),
            events,
            Arc::default(),
        )?;
        host.native = Some(native);
        Ok(Host::Routed(Box::new(host)))
    }
}
impl Native {
    // Only the adapter answering this environment call proves local origin.
    // An older fallback can have the same resolved config as today's peer.
    pub(in crate::assembly) fn environments(
        &self,
        runner: &Runner,
    ) -> io::Result<(Value, Option<Arc<Discovery>>)> {
        self.planned.lock().unwrap().take();
        let reply = runner
            .plan(Method::Environment, vec![])
            .map_err(io::Error::other)?;
        Ok((reply, self.planned.lock().unwrap().take()))
    }
    pub(in crate::assembly) fn peer_install(
        &self,
        runner: Weak<Runner>,
        machine: Weak<DaemonRemote>,
        expected: Value,
    ) -> Arc<Admission> {
        Arc::new(Admission::PeerPython(Box::new(PeerInstall {
            listed: runner.upgrade().and_then(|r| r.lane()?.listed_machine()),
            runner,
            machine,
            expected,
            probe: self.probe.clone(),
        })))
    }
    fn discover(&self, refresh: bool) -> Result<Arc<Discovery>> {
        let mut current = self.current.lock().unwrap();
        if !refresh && let Some(d) = current.as_ref() {
            return Ok(d.clone());
        }
        let call = self
            .worker
            .lock()
            .unwrap()
            .discover(
                self.timeout,
                crate::assembly::host::worker::Asked::default(),
            )
            .map_err(|e| e.to_string())?;
        let d = Arc::new(
            call.rx
                .recv_timeout(self.timeout)
                .map_err(|e| e.to_string())??,
        );
        *current = Some(d.clone());
        Ok(d)
    }
}
impl Adapter for Native {
    fn call(&self, m: Method, args: Vec<Value>) -> Result<Value> {
        if m == Method::Invalidate {
            self.current.lock().unwrap().take();
            return Ok(object! {"recreatedProjects"=>squeal_json::array![]});
        }
        let d = self.discover(m == Method::TestFiles)?;
        if m == Method::Environment {
            *self.planned.lock().unwrap() = Some(d.clone());
        }
        let r = &d.environment.runner;
        Ok(match m {
            Method::TestFiles => {
                Value::Array(d.closures.iter().map(|c| c.test_file.json()).collect())
            }
            Method::Environment => squeal_json::array![
                object! {"project"=>&r.project,"runnerName"=>&r.runner_name,"runnerVersion"=>&r.runner_version,"adapterVersion"=>&r.adapter_version,"resolvedConfig"=>&r.resolved_config,"files"=>&r.files,"observedLoads"=>true}
            ],
            Method::Closure => {
                let c = d
                    .closures
                    .iter()
                    .find(|c| c.test_file.json() == args[0])
                    .ok_or("unknown local pytest file")?;
                object! {"testFile"=>c.test_file.json(),"paths"=>c.paths.iter().map(|p| &**p).collect::<Vec<_>>()}
            }
            _ => return Err("unsupported native pytest call".into()),
        })
    }
    fn run(&self, files: &[Value], run: &RunRequest) -> Result<Value> {
        let evidence = self.evidence.of(run)?;
        let d = self.discover(false)?;
        if self.selected.lock().unwrap().as_ref() != Some(&d.environment.runner.resolved_config) {
            return Err("different pytest environment at fallback".into());
        }
        let files = files
            .iter()
            .map(|f| TestFileRef::from_json(f).ok_or("invalid pytest file"))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Error::from)?;
        let budget =
            Duration::from_millis(run.options["timeoutMs"].as_i64().unwrap_or(3_600_000) as u64)
                + self.timeout;
        let cancel = {
            let mut worker = self.worker.lock().unwrap();
            let mut evidence = evidence.lock().unwrap();
            evidence.begin()?;
            let Run::Native(call, cancel) = worker
                .run(&files, run.options.clone(), budget)
                .map_err(|e| e.to_string())?
            else {
                unreachable!()
            };
            evidence.native = Some(call);
            let admission = d.admission.as_ref();
            evidence.record_selection(admission.and_then(|a| a.local_selection()));
            cancel
        };
        let mut forwarded = false;
        loop {
            let mut evidence = evidence.lock().unwrap();
            if let Some(report) = evidence.poll()? {
                return Ok(report.clone());
            }
            let requested = run.cancelled();
            if !forwarded && (requested || run.stopping()) {
                cancel.store(true, Ordering::Release);
                if requested {
                    evidence.record_delivery(true);
                }
                forwarded = true;
            }
            drop(evidence);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

// Quiet retires the planning host. A short-lived comparison must neither
// retain its native worker nor substitute the worktree Python installation.
struct PeerOnly;
impl Adapter for PeerOnly {
    fn call(&self, _: Method, _: Vec<Value>) -> Result<Value> {
        Err("cannot verify the peer install here".into())
    }
    fn run(&self, _: &[Value], _: &RunRequest) -> Result<Value> {
        Err("install probe cannot run tests".into())
    }
}

pub(in crate::assembly) struct PeerInstall {
    listed: Option<(Weak<squeal_remote::machine_share::SharedMachine>, u64)>,
    runner: Weak<Runner>,
    machine: Weak<DaemonRemote>,
    probe: LaneSpec,
    expected: Value,
}
impl PeerInstall {
    pub(in crate::assembly) fn asleep(&self) -> bool {
        self.listed
            .as_ref()
            .is_some_and(|(peer, generation)| peer.upgrade().is_some_and(|p| p.slept(*generation)))
    }
    fn probe_for(&self, retry: Option<&Arc<ListingRetry>>) -> LaneSpec {
        let mut spec = self.probe.clone();
        // A cancelled comparison can overlap its replacement. Do not
        // change the scope of a probe that is still connecting.
        spec.retry = ListingScope::default();
        spec.retry.set(retry);
        spec
    }
    pub(in crate::assembly) fn current(
        &self,
        quiet: bool,
        retry: Option<&Arc<ListingRetry>>,
    ) -> io::Result<bool> {
        // Sleep ended the session, not the listing. Only its own machine
        // can stand for that install until the next wake. The engine still
        // compares settings, local installations and the worktree on disk.
        if let Some((peer, _)) = &self.listed
            && self.asleep()
        {
            return Ok(quiet
                || self
                    .runner
                    .upgrade()
                    .and_then(|r| r.lane())
                    .is_some_and(|lane| lane.asleep_on(peer)));
        }
        let reply = if quiet {
            let Some(machine) = self.machine.upgrade() else {
                return Ok(false);
            };
            let probe = machine.wrap(self.probe_for(retry));
            let reply = probe
                .plan(Method::Environment, vec![])
                .map_err(io::Error::other);
            probe.close().map_err(io::Error::other)?;
            reply?
        } else {
            let Some(live) = self.runner.upgrade() else {
                return Ok(false);
            };
            let Some(lane) = live.lane() else {
                return Ok(false);
            };
            let Some(observed) = lane
                .recheck_environment_with(retry.map(Arc::as_ref))
                .map_err(io::Error::other)?
            else {
                return Ok(false);
            };
            if !live
                .lane()
                .is_some_and(|current| Arc::ptr_eq(&current, &lane))
            {
                return Ok(false);
            }
            observed
        };
        let Some([observed]) = reply.as_array().map(Vec::as_slice) else {
            return Ok(false);
        };
        // The transport's Node version is not a native producer input (D14).
        Ok([
            "project",
            "runnerName",
            "runnerVersion",
            "adapterVersion",
            "resolvedConfig",
        ]
        .iter()
        .all(|&key| observed[key] == self.expected[key])
            && ["platform", "arch"]
                .iter()
                .all(|&key| observed["core"][key] == self.expected["core"][key]))
    }
}

#[cfg(test)]
mod retry;
