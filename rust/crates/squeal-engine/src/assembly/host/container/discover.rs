use super::*;
impl Target {
    pub(super) fn discover(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        dir: &Path,
    ) -> io::Result<(Discovery, Selection)> {
        if self.kind != HostRunner::Pytest {
            let scratch = RunLogs::create(&dir.join("logs"))?;
            let result = self.js_discover(tree, runner, &scratch.path);
            scratch.cleanup()?;
            return result.map(|(discovery, ready)| {
                (
                    discovery,
                    Selection {
                        ready,
                        pytest: None,
                    },
                )
            });
        }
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
        let hash = python::string(&graph.image[1])?;
        if hash.len() != 64 {
            return Err(io::Error::other("invalid in-image pytest proof"));
        }
        let mut env = RunnerEnvironment {
            project: p.name.clone(),
            runner_name: "pytest".into(),
            runner_version: python::string(&graph.image[0])?,
            adapter_version: "4".into(),
            resolved_config: squeal_json::to_string(
                &object! {"project"=>self.project.clone(),"hash"=>&hash},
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
        Ok((
            graph.discovery(producer, env),
            Selection {
                ready,
                pytest: Some(hash),
            },
        ))
    }
}
