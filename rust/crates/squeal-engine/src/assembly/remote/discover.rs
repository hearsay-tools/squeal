use super::*;
use crate::keying::{Identity, Producer};
use squeal_wire::{
    ClientError, Method,
    runner::{self, Closure, Environment},
};

pub(in crate::assembly) struct Discovered {
    projects: Vec<(Environment, Identity)>,
    native: Option<Arc<host::Discovery>>,
    peer: Option<Arc<host::Admission>>,
    closures: Vec<Closure>,
}
impl Discovered {
    pub(in crate::assembly) fn submit(
        h: &host::Routed,
        changes: &[InvalidatedPath],
        remote: &Remote,
        budget: Duration,
    ) -> Result<host::Reply<Self>, ClientError> {
        let changes = changes
            .iter()
            .map(InvalidatedPath::json)
            .collect::<Vec<_>>();
        let local = h.identity.clone();
        let python = h.native.clone();
        let live = Arc::downgrade(&h.runner);
        let machine = Arc::downgrade(remote.handle.as_ref().unwrap());
        let listing = remote.listing.clone();
        h.submit(budget, move |r, stop| {
            if !changes.is_empty() {
                runner::invalidation(r.invalidate(&changes).map_err(|e| {
                    *listing.lock().unwrap() = Some((e.to_string(), e.reason.clone()));
                    io::Error::other(e)
                })?)
                .map_err(io::Error::other)?;
            }
            let list = r.plan(Method::TestFiles, vec![]).map_err(|e| {
                *listing.lock().unwrap() = Some((e.to_string(), e.reason.clone()));
                io::Error::other(e)
            })?;
            let files = runner::files(&list).map_err(io::Error::other)?;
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
            for e in environments
                .as_array()
                .ok_or_else(|| io::Error::other("missing environments"))?
            {
                let env = runner::environment_entry(e).map_err(io::Error::other)?;
                let producer = if let Some(py) = &python {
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
                } else if let Some(c) = e.get("core") {
                    Identity::container(
                        c["nodeVersion"].as_str().unwrap_or(""),
                        c["platform"].as_str().unwrap_or(""),
                        c["arch"].as_str().unwrap_or(""),
                    )?
                } else {
                    local.clone()
                };
                projects.push((env, producer));
            }
            let mut closures = vec![];
            for f in files {
                if stop.load(Ordering::Acquire) {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let v = r
                    .plan(Method::Closure, vec![f.json()])
                    .map_err(io::Error::other)?;
                closures.push(runner::closure(v, f).map_err(io::Error::other)?);
            }
            Ok(Self {
                projects,
                closures,
                native,
                peer,
            })
        })
    }
    pub(in crate::assembly) fn accept(
        self,
        scan: &mut Scan,
        config: &Config,
        part: usize,
    ) -> Result<(), ClientError> {
        let kind = match config.hosts[part] {
            Spec::Js(k, _) => k,
            Spec::Pytest(_) => squeal_wire::HostRunner::Pytest,
            _ => unreachable!(),
        };
        let expected = config.hosts[part].required_project();
        let invalid = || ClientError::Invalid("inconsistent routed inventory".into());
        let id = slot(part)?;
        if self.projects.is_empty() {
            return Err(invalid());
        }
        for (env, identity) in self.projects {
            let name = &env.runner.project;
            if env.runner.runner_name != kind.as_str()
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
        Ok(())
    }
}
