use super::*;
use crate::keying::{Identity, Producer};
use host::facts::Routable;
use squeal_remote::{connect::OpenCalls, daemon_lane::Runner, lane::PlanError};
use squeal_wire::{
    ClientError, Method,
    runner::{self, Affected, Closure, Environment, Places, Shared},
};
use std::{
    sync::{atomic::AtomicUsize, mpsc},
    time::Instant,
};

/// Walks asked of a lane at once, as `CLOSURE_CONCURRENCY` in TypeScript
/// (026-32). One at a time, every test file costs a round trip.
const WALKS: usize = 16;

pub(in crate::assembly) struct Discovery {
    rx: mpsc::Receiver<io::Result<Discovered>>,
    progress: Arc<Mutex<Progress>>,
    budget: Duration,
}

type Failure = (ClientError, Option<Value>);

struct Progress {
    method: Method,
    since: Instant,
    /// Each message has a limit of its own, which its connection keeps: for
    /// each part of a large change, for an install, for the answer. The budget
    /// is for the time between them (032-1363).
    calls: OpenCalls,
    /// Not the published files, environment and machine once more.
    moved: bool,
    walks: Walks,
}

/// What the lane has answered so far. An edit can end the scan at any call;
/// the next scan goes on from here.
#[derive(Default)]
struct Walks {
    files: Vec<TestFileRef>,
    projects: Vec<(Environment, Identity)>,
    /// By file. The lane may answer in any order.
    closures: Vec<Option<Closure>>,
    /// Kept walks that were not needed yet.
    known: Option<scan::Part>,
    /// `files` are only those that an edit names.
    left_out: bool,
}

impl Walks {
    /// The next scan may have taken everything here between this call's last
    /// check and its answer. Nothing is left to fill then.
    fn answer(&mut self, n: usize, walk: Closure) -> io::Result<()> {
        let slot = self.closures.get_mut(n).ok_or(io::ErrorKind::Interrupted)?;
        *slot = Some(walk);
        Ok(())
    }
}

impl Progress {
    fn limit(&self, budget: Duration) -> Duration {
        // testFiles can be the first call on a cold lane. It waits for the
        // remote tree, install and runner startup first. Respect the
        // transport's start window; the calls after it use the call budget.
        if self.method == Method::TestFiles {
            let start = squeal_remote::connect::Deadlines::default().start_ms;
            return budget.max(Duration::from_millis(start));
        }
        budget
    }

    fn is_over(&self, budget: Duration) -> bool {
        self.calls.idle(self.since) >= self.limit(budget)
    }

    fn timeout(&self, budget: Duration) -> ClientError {
        ClientError::Lost {
            reason: format!(
                "routed {} timed out after {} ms",
                self.method.as_str(),
                self.limit(budget).as_millis()
            )
            .into(),
            timed_out: true,
            stderr: String::new(),
        }
    }
}

pub(in crate::assembly) struct Discovered {
    projects: Vec<(Environment, Identity)>,
    native: Option<Arc<host::Discovery>>,
    peer: Option<Arc<host::Admission>>,
    closures: Vec<Closure>,
    /// None if its walks have to say it (`ask_late`).
    reached: Option<Affected>,
    /// Only the tests that an edit names were walked.
    left_out: bool,
}
/// What a JS lane says of one of its projects: its environment, and the machine
/// that has it.
fn js_project(e: &Value, here: &Identity, shared: &Shared) -> io::Result<(Environment, Identity)> {
    let mut env = runner::environment_entry(e, shared).map_err(io::Error::other)?;
    env.elsewhere = Some(Places::read(&e["places"]));
    let Some(c) = e.get("core") else {
        return Ok((env, here.clone()));
    };
    let text = |key: &str| c[key].as_str().unwrap_or("");
    let there = Identity::container(text("nodeVersion"), text("platform"), text("arch"))?;
    Ok((env, there))
}
/// The files, environments and machine that a lane names once more.
pub(in crate::assembly) type Listed = (Vec<TestFileRef>, Vec<(Environment, Identity)>);
/// Ask a lane which test files these paths reach.
fn affected(r: &Runner, paths: &[String]) -> io::Result<Affected> {
    let v = r
        .plan(Method::Affected, vec![paths.into()])
        .map_err(io::Error::other)?;
    runner::affected(v).map_err(io::Error::other)
}
impl host::Routed {
    /// It answers without a new connection, install or wake.
    pub(in crate::assembly) fn is_connected(&self) -> bool {
        let lane = self.runner.lane();
        lane.is_some_and(|lane| lane.listed_machine().is_some())
    }
    pub(in crate::assembly) fn affected(
        &self,
        paths: Vec<String>,
        budget: Duration,
    ) -> Result<host::Reply<Affected>, ClientError> {
        let rx = self.submit(move |r, _| affected(r, &paths))?;
        Ok(host::Reply::new(rx, budget).of_lane(&self.open_calls))
    }
    /// For a run that has ended (032-1032). None: the session that listed is
    /// gone, or an edit is on its way to it.
    pub(in crate::assembly) fn list_again(
        &self,
        budget: Duration,
    ) -> Result<host::Reply<Option<Listed>>, ClientError> {
        let here = self.identity.clone();
        let rx = self.submit(move |r, _| {
            let asked = r.lane().map(|lane| lane.list_again()).transpose();
            let Some((files, environments)) = asked.map_err(io::Error::other)?.flatten() else {
                return Ok(None);
            };
            let files = runner::files(&files).map_err(io::Error::other)?;
            let shared = Shared::default();
            let missing = || io::Error::other("missing environments");
            let projects = environments.as_array().ok_or_else(missing)?;
            let projects = projects.iter().map(|e| js_project(e, &here, &shared));
            Ok(Some((files, projects.collect::<io::Result<_>>()?)))
        })?;
        Ok(host::Reply::new(rx, budget).of_lane(&self.open_calls))
    }
}
impl Discovery {
    pub(in crate::assembly) fn submit(
        h: &host::Routed,
        changes: &[InvalidatedPath],
        known: Option<scan::Part>,
        pick: Option<first::Pick>,
        // The part, and what the first part had of it.
        first: Option<(usize, Arc<first::Lanes>)>,
        remote: &Remote,
        budget: Duration,
    ) -> Result<Self, ClientError> {
        let edits = changes.to_vec();
        let changes = changes
            .iter()
            .map(InvalidatedPath::json)
            .collect::<Vec<_>>();
        let local = h.identity.clone();
        let python = h.native.clone();
        let live = Arc::downgrade(&h.runner);
        let machine = Arc::downgrade(remote.handle.as_ref().unwrap());
        let progress = Arc::new(Mutex::new(Progress {
            method: if changes.is_empty() {
                Method::TestFiles
            } else {
                Method::Invalidate
            },
            since: Instant::now(),
            calls: h.open_calls.clone(),
            moved: false,
            walks: Walks {
                known,
                ..Walks::default()
            },
        }));
        // A superseding edit can discard the scan without retiring the host.
        // Don't keep walking its old inventory ahead of the replacement.
        let active = Arc::downgrade(&progress);
        let rx = h.submit(move |r, stop| {
            // Only a decoded planning reply earns the next call a fresh
            // budget. A late reply cannot revive a stall even if the owner
            // hasn't polled it yet.
            let advance = |method| -> io::Result<()> {
                if stop.load(Ordering::Acquire) {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let active = active.upgrade().ok_or(io::ErrorKind::Interrupted)?;
                let mut p = active.lock().unwrap();
                if p.is_over(budget) {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                if let Some(method) = method {
                    p.method = method;
                    p.since = Instant::now();
                }
                Ok(())
            };
            let found = || active.upgrade().ok_or(io::ErrorKind::Interrupted);
            advance(None)?;
            let paths = scan::edited(&edits);
            let mut reached = None;
            if !changes.is_empty() {
                let reply = runner::invalidation(r.invalidate(&changes).map_err(io::Error::other)?)
                    .map_err(io::Error::other)?;
                {
                    let found = found()?;
                    let known = &mut found.lock().unwrap().walks.known;
                    if reply.relist == Some(true) || !reply.recreated_projects.is_empty() {
                        *known = None;
                    }
                    if let Some(walks) = known {
                        reached = walks.reached(&edits);
                    }
                }
                advance(Some(Method::TestFiles))?;
            }
            let list = r
                .plan(Method::TestFiles, vec![])
                .map_err(io::Error::other)?;
            let mut files = runner::files(&list).map_err(io::Error::other)?;
            if let Some((part, lanes)) = &first {
                lanes.listed(*part, &files);
            }
            let pick = pick.as_ref().filter(|p| p.leaves_out(files.len()));
            if let Some(pick) = pick {
                files = pick.of(&files);
            }
            advance(Some(Method::Environment))?;
            let (environments, native) = match &python {
                Some(py) => py.environments(r)?,
                None => (
                    r.plan(Method::Environment, vec![])
                        .map_err(io::Error::other)?,
                    None,
                ),
            };
            let mut projects = vec![];
            let mut peer = None;
            let shared = Shared::default();
            for e in environments
                .as_array()
                .ok_or_else(|| io::Error::other("missing environments"))?
            {
                let Some(py) = &python else {
                    projects.push(js_project(e, &local, &shared)?);
                    continue;
                };
                let env = runner::environment_entry(e, &shared).map_err(io::Error::other)?;
                let producer = {
                    let config = &env.runner.resolved_config;
                    let value = squeal_json::parse(config).map_err(io::Error::other)?;
                    let hash = value["hash"]
                        .as_str()
                        .filter(|h| !h.is_empty())
                        .ok_or_else(|| io::Error::other("missing pytest install"))?;
                    *py.selected.lock().unwrap() = Some(config.clone());
                    if native.is_none() {
                        peer = Some(py.peer_install(live.clone(), machine.clone(), e.clone()));
                    }
                    if let Some(c) = e.get("core") {
                        Identity::remote_pytest(
                            hash,
                            c["platform"].as_str().unwrap_or(""),
                            c["arch"].as_str().unwrap_or(""),
                        )?
                    } else {
                        Identity::pytest(hash)
                    }
                };
                projects.push((env, producer));
            }
            if let Some((part, lanes)) = &first {
                lanes.named(*part, projects.iter().map(|(e, i)| (e, i)));
            }
            // The lane just named its files, environment and machine again.
            let asked: Vec<_> = {
                let found = found()?;
                let mut p = found.lock().unwrap();
                let mut known = p.walks.known.take_if(|k| k.matches_routed(&projects));
                p.moved = !known.as_ref().is_some_and(|k| k.lists(&files));
                let closures: Vec<_> = files
                    .iter()
                    .map(|f| known.as_mut().and_then(|k| k.take(f)))
                    .collect();
                let asked = files.iter().cloned().enumerate();
                let asked = asked.filter(|(n, _)| closures[*n].is_none()).collect();
                p.walks = Walks {
                    files,
                    projects,
                    closures,
                    known,
                    left_out: pick.is_some(),
                };
                asked
            };
            let next = AtomicUsize::new(0);
            let walk = || -> io::Result<()> {
                while let Some((n, f)) = asked.get(next.fetch_add(1, Ordering::Relaxed)) {
                    advance(Some(Method::Closure))?;
                    let v = r
                        .plan(Method::Closure, vec![f.json()])
                        .map_err(io::Error::other)?;
                    let walk = runner::closure(v, f.clone(), &shared).map_err(io::Error::other)?;
                    // A lane that answers one by one still has its others to
                    // answer when the last call was sent.
                    advance(Some(Method::Closure))?;
                    found()?.lock().unwrap().walks.answer(*n, walk)?;
                }
                Ok(())
            };
            std::thread::scope(|s| {
                let workers: Vec<_> = (0..WALKS.min(asked.len()))
                    .map(|_| {
                        s.spawn(|| {
                            walk().inspect_err(|_| next.store(asked.len(), Ordering::Relaxed))
                        })
                    })
                    .collect();
                workers
                    .into_iter()
                    .map(|w| w.join().unwrap())
                    .fold(Ok(()), io::Result::and)
            })?;
            // Nothing here asks a native runner later (`ask_late`).
            if python.is_some() && reached.is_none() && !paths.is_empty() && pick.is_none() {
                advance(Some(Method::Affected))?;
                reached = affected(r, &paths).ok();
            }
            advance(None)?;
            // An edit can come before the owner takes this answer. So the walks
            // stay where that finds them (`walks`), until `try_take`.
            Ok(Discovered {
                projects: vec![],
                closures: vec![],
                native,
                peer,
                reached,
                left_out: pick.is_some(),
            })
        })?;
        Ok(Self {
            rx,
            progress,
            budget,
        })
    }

    /// The walks this call has answered or kept. Not for a native runner: its
    /// own proof goes with the whole answer.
    pub(in crate::assembly) fn walks(&self) -> Option<scan::Part> {
        let mut walks = std::mem::take(&mut self.progress.lock().unwrap().walks);
        if walks.projects.is_empty() {
            return walks.known;
        }
        // Its tests are not all that an edit can reach (`Part::is_walked`).
        if walks.left_out {
            walks.files.clear();
        }
        Some(scan::Part::new(
            walks.files,
            walks.projects,
            walks.closures.into_iter().flatten().collect(),
            walks.known,
        ))
    }

    pub(in crate::assembly) fn moved(&self) -> bool {
        self.progress.lock().unwrap().moved
    }

    // Only the owner of the current scan can publish a listing failure. A
    // late worker reply cannot replace a timeout or a newer revision's note.
    pub(in crate::assembly) fn try_take(&self) -> Option<Result<Discovered, Failure>> {
        let mut progress = self.progress.lock().unwrap();
        let (error, reason) = match self.rx.try_recv() {
            Ok(Ok(mut reply)) => {
                let walks = std::mem::take(&mut progress.walks);
                reply.projects = walks.projects;
                reply.closures = walks.closures.into_iter().flatten().collect();
                return Some(Ok(reply));
            }
            Ok(Err(e)) if e.kind() == io::ErrorKind::TimedOut => {
                (progress.timeout(self.budget), None)
            }
            Ok(Err(e)) => {
                let reason = e
                    .get_ref()
                    .and_then(|e| e.downcast_ref::<PlanError>())
                    .and_then(|e| e.reason.clone());
                // Not the call: the next host fails at another one for the
                // same reason (032-1276).
                (ClientError::Invalid(e.to_string()), reason)
            }
            Err(mpsc::TryRecvError::Disconnected) => (ClientError::Closed, None),
            Err(mpsc::TryRecvError::Empty) if !progress.is_over(self.budget) => return None,
            Err(_) => (progress.timeout(self.budget), None),
        };
        Some(Err((error, reason)))
    }
}
impl Discovered {
    /// What a lane says of one project, before any walk.
    #[cfg(test)]
    pub(in crate::assembly) fn of(project: Environment, identity: Identity) -> Self {
        Self {
            projects: vec![(project, identity)],
            native: None,
            peer: None,
            closures: vec![],
            reached: None,
            left_out: false,
        }
    }
    pub(in crate::assembly) fn accept(
        self,
        scan: &mut Scan,
        config: &Config,
        part: usize,
    ) -> Result<(), ClientError> {
        let spec = &config.hosts[part];
        assert_ne!(spec.at().place.facts().routable, Routable::No);
        let expected = spec.required_project();
        let invalid = || ClientError::Invalid("inconsistent routed inventory".into());
        let id = slot(part)?;
        if self.projects.is_empty() {
            return Err(invalid());
        }
        for (env, identity) in self.projects {
            let name = &env.runner.project;
            if env.runner.runner_name != spec.runner()
                || env.runner.runner_version == "unavailable"
                || expected.is_some_and(|p| p != name)
                || scan.parts.insert(name.clone(), id).is_some()
            {
                return Err(invalid());
            }
            let mut tree = config.effective.clone();
            if let Some(d) = &self.native {
                tree = d.producer.env.clone();
                scan.incomplete.extend(d.incomplete.clone());
                if let Some(a) = &d.admission {
                    scan.admissions.insert(name.clone(), a.clone());
                }
            } else if let Some(proof) = &self.peer {
                scan.admissions.insert(name.clone(), proof.clone());
            }
            scan.producers.push((
                name.clone(),
                Producer {
                    identity,
                    env: tree,
                },
            ));
            scan.environments.push(env);
        }
        if self
            .closures
            .iter()
            .any(|c| scan.parts.get(&c.test_file.project) != Some(&id))
        {
            return Err(invalid());
        }
        scan.closures.extend(self.closures);
        scan.left_out |= self.left_out;
        if let Some(reached) = self.reached {
            scan.affected.insert(part, reached);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(path: &str) -> Closure {
        let file = TestFileRef::new("app", path);
        let reply = squeal_json::object! {"testFile" => file.json(), "paths" => squeal_json::array![path], "imports" => squeal_json::array![]};
        runner::closure(reply, file, &Shared::default()).unwrap()
    }

    /// All that it was asked for is answered, but it was not asked for all.
    #[test]
    fn a_first_part_does_not_say_what_an_edit_reaches() {
        for left_out in [false, true] {
            let runner = squeal_keys::environment::RunnerEnvironment {
                project: "app".into(),
                runner_name: "vitest".into(),
                runner_version: "1".into(),
                adapter_version: "1".into(),
                resolved_config: "{}".into(),
                files: vec![],
            };
            let project = Environment {
                runner,
                root: None,
                observed_loads: true,
                packages: None,
                imports: None,
                roots: None,
                filters_from: None,
                optional_files: vec![],
                elsewhere: Some(Default::default()),
                walks: None,
            };
            let (_tx, rx) = mpsc::channel();
            let call = Discovery {
                rx,
                progress: Arc::new(Mutex::new(Progress {
                    method: Method::Closure,
                    since: Instant::now(),
                    calls: OpenCalls::default(),
                    moved: false,
                    walks: Walks {
                        files: vec![TestFileRef::new("app", "a")],
                        projects: vec![(project, Identity::native())],
                        closures: vec![Some(walk("a"))],
                        known: None,
                        left_out,
                    },
                })),
                budget: Duration::from_secs(1),
            };
            let kept = call.walks().unwrap();
            assert_eq!(kept.size(), 1);
            assert_eq!(kept.is_walked(), !left_out);
        }
    }

    /// A worker holds its strong reference when the edit takes the walks.
    #[test]
    fn an_answer_after_the_walks_were_taken_is_an_interruption() {
        let progress = Arc::new(Mutex::new(Progress {
            method: Method::Closure,
            since: Instant::now(),
            calls: OpenCalls::default(),
            moved: false,
            walks: Walks {
                closures: vec![None, None],
                ..Walks::default()
            },
        }));
        let worker = Arc::downgrade(&progress).upgrade().unwrap();
        let (_tx, rx) = mpsc::channel();
        let call = Discovery {
            rx,
            progress,
            budget: Duration::from_secs(1),
        };
        worker.lock().unwrap().walks.answer(0, walk("a")).unwrap();
        call.walks();
        drop(call);
        let late = worker.lock().unwrap().walks.answer(1, walk("b"));
        assert_eq!(late.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }
}
