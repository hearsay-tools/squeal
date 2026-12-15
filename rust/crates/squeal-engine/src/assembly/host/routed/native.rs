//! Translate the lane's local calls to the existing native worker. Discovery
//! and execution share its verified Python install; transport Node is not it.
use super::*;
use squeal_remote::settings::RemoteRunner;

pub(in crate::assembly) struct Native {
    worker: Mutex<Worker>,
    current: Mutex<Option<Arc<Discovery>>>,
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
    ) -> io::Result<Host> {
        let Host::Pytest(worker) = Host::native(reg, Spec::Pytest(project.clone()), &policy, nice)?
        else {
            unreachable!()
        };
        let native = Arc::new(Native {
            worker: Mutex::new(worker),
            current: Mutex::default(),
            selected: Mutex::default(),
            timeout: reg.call_timeout,
        });
        let options = object! {"childEnv"=>object!{},"process"=>object!{"project"=>project,"tempDir"=>text(reg.env.temp())?}};
        let mut spec = LaneSpec::new(
            RemoteRunner::Pytest,
            native.clone(),
            options,
            Arc::new(move || policy.clone()),
        );
        let (send, events) = mpsc::channel();
        spec.event = Arc::new(move |event| {
            let _ = send.send(event.clone());
        });
        Self::bind(
            remote,
            spec,
            None,
            Some(native),
            Arc::new(AtomicI64::new(std::process::id().into())),
            events,
            Arc::default(),
        )
    }
}
impl Native {
    pub(in crate::assembly) fn snapshot(&self) -> Option<Arc<Discovery>> {
        self.current.lock().unwrap().clone()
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
            .discover(self.timeout)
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
                object! {"testFile"=>c.test_file.json(),"paths"=>&c.paths}
            }
            _ => return Err("unsupported native pytest call".into()),
        })
    }
    fn run(&self, files: &[Value], run: &RunRequest) -> Result<Value> {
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
        let Run::Native(call, cancel) = self
            .worker
            .lock()
            .unwrap()
            .run(&files, run.options.clone(), budget)
            .map_err(|e| e.to_string())?
        else {
            unreachable!()
        };
        loop {
            if run.cancelled() {
                cancel.store(true, Ordering::Release);
            }
            if let Some(reply) = call.try_take() {
                return reply.map_err(|e| e.to_string().into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
