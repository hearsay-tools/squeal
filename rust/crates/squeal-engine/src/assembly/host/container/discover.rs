use super::{
    kept::{Collected, Kept, Listing, installed},
    *,
};

/// What this worker has listed.
#[derive(Default)]
pub(super) struct Listed {
    kept: Option<Kept>,
    /// Where the last JS listing found the project.
    root: Option<String>,
}

impl Target {
    pub(super) fn discover(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        dir: &Path,
        changes: Option<u64>,
        listed: &mut Listed,
    ) -> io::Result<(Discovery, Selection)> {
        if let Some(kept) = listed.kept.take()
            && let Some(answer) = self.again(tree, runner, dir, changes, &kept)?
        {
            listed.kept = Some(kept);
            return Ok(answer);
        }
        if self.kind == HostRunner::Pytest {
            let (answer, listing) = self.graph(tree, runner, dir)?;
            listed.kept = changes.map(|changes| Kept {
                changes,
                ready: answer.1.ready.clone(),
                listing,
            });
            return Ok(answer);
        }
        // An install that moves during the listing is in no listing.
        let before = listed.root.as_deref().and_then(|r| installed(tree, r));
        let scratch = RunLogs::create(&dir.join("logs"))?;
        let result = self.js_discover(tree, runner, &scratch.path);
        scratch.cleanup()?;
        let (data, started) = result?;
        let (discovery, ready) = self.js_listing(tree, started.clone(), &data)?;
        let root = discovery.environment.root.clone().unwrap_or_default();
        if let (Some(changes), Some(before)) = (changes, before)
            && listed.root.as_ref() == Some(&root)
            && installed(tree, &root).as_ref() == Some(&before)
        {
            listed.kept = Some(Kept {
                changes,
                ready: started,
                listing: Listing::Js {
                    data,
                    install: (root.clone(), before),
                },
            });
        }
        listed.root = Some(root);
        Ok((
            discovery,
            Selection {
                ready,
                pytest: None,
            },
        ))
    }

    fn graph(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        dir: &Path,
    ) -> io::Result<((Discovery, Selection), Listing)> {
        let p = python::project(&self.project)?;
        let command = pytest::command(tree, &p)?;
        let ready = runner
            .preflight_cancellable(&command, Some(&self.stop))
            .map_err(refused)?;
        let producer = self.producer(tree, &ready)?;
        let scratch = RunLogs::create(&dir.join("logs"))?;
        let graph = graph::build(&producer.env, &p, None, &scratch.path, |args, out, err| {
            let mut batch = Batch::new(&command, out.into(), err.into(), self.budget);
            batch.args = args;
            let report = runner
                .run_batch(&batch, Some(&self.stop))
                .map_err(refused)?;
            if let Some(error) = report.cleanup_error {
                return Err(refused(error));
            }
            if report.outcome != HostOutcome::Pass {
                return Err(io::Error::other(format!(
                    "container pytest graph: {:?}",
                    report.outcome
                )));
            }
            Ok(())
        });
        scratch.cleanup()?;
        let mut graph = graph?;
        let proof = Arc::new(Proof::parse(&graph.image)?);
        let mut env = RunnerEnvironment {
            project: p.name.clone(),
            runner_name: "pytest".into(),
            runner_version: python::string(&graph.image[0])?,
            adapter_version: "4".into(),
            resolved_config: squeal_json::to_string(
                &object! {"project"=>self.project.clone(),"hash"=>&proof.hash},
            ),
            files: std::mem::take(&mut graph.plugins),
        };
        if let Some(config) =
            squeal_hosts::pytest::environment::find_config(tree.root(), &p.directory(tree)?)?
        {
            env.files.push(
                text(
                    config
                        .path
                        .strip_prefix(tree.root())
                        .map_err(io::Error::other)?,
                )?
                .into(),
            );
        }
        ready.key.apply(&mut env);
        let listing = Listing::Pytest(Box::new(Collected {
            graph: graph.pack(),
            image: std::mem::replace(&mut graph.image, Value::Null),
            proof: proof.clone(),
            producer: producer.clone(),
            runner: env.clone(),
        }));
        Ok((
            (
                graph.discovery(producer, env),
                Selection {
                    ready,
                    pytest: Some(proof),
                },
            ),
            listing,
        ))
    }
}
