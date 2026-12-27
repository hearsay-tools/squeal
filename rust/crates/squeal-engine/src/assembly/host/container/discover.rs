use super::{
    kept::{Collected, Kept, Listing, installed},
    *,
};
use std::sync::atomic::AtomicU64;
use worker::Asked;

/// Of all listings in all containers.
static LISTINGS: AtomicU64 = AtomicU64::new(0);

/// What this worker has listed.
#[derive(Default)]
pub(super) struct Listed {
    kept: Option<Kept>,
    /// Of the last listing that was made, and not only given again.
    number: u64,
    /// Where the last JS listing found the project.
    root: String,
    warm: js::Warm,
}
impl Listed {
    pub fn number(&self) -> u64 {
        self.number
    }
    pub fn remark(&mut self, target: &Target) -> Option<String> {
        self.warm.remark(target)
    }
    pub fn place<'a, 'env>(
        &'a mut self,
        tree: &'a WorktreeEnv,
        runner: &'a mut ContainerRunner<'env>,
        dir: &'a Path,
    ) -> (js::Place<'a, 'env>, &'a mut js::Warm) {
        let place = js::Place {
            tree,
            runner,
            dir,
            root: &self.root,
        };
        (place, &mut self.warm)
    }
}

impl Target {
    pub(super) fn discover(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        dir: &Path,
        asked: &Asked,
        listed: &mut Listed,
    ) -> io::Result<(Discovery, Selection)> {
        if let Some(kept) = listed.kept.take()
            && asked.edits.is_empty()
            && let Some(answer) = self.again(tree, runner, dir, asked.changes, &kept)?
        {
            listed.kept = Some(kept);
            return Ok(answer);
        }
        listed.number = LISTINGS.fetch_add(1, Ordering::Relaxed);
        if self.kind == HostRunner::Pytest {
            let (answer, listing) = self.graph(tree, runner, dir)?;
            listed.kept = asked.changes.map(|changes| Kept {
                changes,
                ready: answer.1.ready.clone(),
                listing,
            });
            return Ok(answer);
        }
        // An install that moves during the listing is in no listing.
        let before = installed(tree, &listed.root);
        let (mut place, warm) = listed.place(tree, runner, dir);
        let (host, frames, started) = match warm.list(self, &mut place, &asked.edits)? {
            Some(answer) => answer,
            None => {
                let scratch = RunLogs::create(&dir.join("logs"))?;
                let result = self.js_discover(tree, runner, &scratch.path);
                scratch.cleanup()?;
                result?
            }
        };
        let data = squeal_json::to_string(&Value::Array(frames.clone()));
        let (discovery, ready) = self.js_listing(tree, started.clone(), &host, frames)?;
        let root = discovery.environment.root.clone().unwrap_or_default();
        if let (Some(changes), Some(before)) = (asked.changes, before)
            && listed.root == root
            && installed(tree, &root).as_ref() == Some(&before)
        {
            listed.kept = Some(Kept {
                changes,
                ready: started,
                listing: Listing::Js {
                    started: Box::new(host),
                    data,
                    install: (root.clone(), before),
                },
            });
        }
        listed.root = root;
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
            // The open shell saves a `docker exec`. What went wrong there, the
            // command of its own tells.
            let said = runner.ask_next(&batch, Some(&self.stop));
            if let Some(said) = said.map_err(refused)? {
                return fs::write(&batch.stdout, said);
            }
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
