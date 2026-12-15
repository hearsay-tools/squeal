use super::*;
use crate::keying::{Identity, Producer};
use squeal_wire::{
    ClientError, Method,
    runner::{self, Closure, Environment},
};

pub(in crate::assembly) struct Discovered {
    projects: Vec<(Environment, Identity)>,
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
            let environments = r
                .plan(Method::Environment, vec![])
                .map_err(io::Error::other)?;
            let mut projects = vec![];
            for e in environments
                .as_array()
                .ok_or_else(|| io::Error::other("missing environments"))?
            {
                let producer = if let Some(c) = e.get("core") {
                    Identity::container(
                        c["nodeVersion"].as_str().unwrap_or(""),
                        c["platform"].as_str().unwrap_or(""),
                        c["arch"].as_str().unwrap_or(""),
                    )?
                } else {
                    local.clone()
                };
                projects.push((
                    runner::environment_entry(e).map_err(io::Error::other)?,
                    producer,
                ));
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
            Ok(Self { projects, closures })
        })
    }
    pub(in crate::assembly) fn accept(
        self,
        scan: &mut Scan,
        config: &Config,
        part: usize,
    ) -> Result<(), ClientError> {
        let Spec::Js(kind, _) = config.hosts[part] else {
            unreachable!()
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
            scan.producers.push((
                name.clone(),
                Producer {
                    identity,
                    env: config.effective.clone(),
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
