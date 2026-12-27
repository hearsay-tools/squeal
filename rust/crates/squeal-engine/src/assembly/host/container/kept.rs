//! The last listing, for a question without a change since: each run asks again
//! when it ends, and so do readers. The change count covers every file that the
//! listing reads here, also one that a test wrote on the mount. What it does
//! not cover is compared each time: image, target, consent, the packages and Node.
//! In doubt the whole listing is read again (032-888).
use super::*;
use crate::install::DiskInstall;
use squeal_hosts::pytest::Slot;
use squeal_keys::packages::Fingerprints;
use squeal_wire::HostStarted;
use std::thread::{self, JoinHandle};

const ASK: &str = r#"
# squeal-graph: only the probe, not the graph.
with open(sys.argv[1]) as f: overlay = json.load(f)
print(json.dumps(probe(overlay, sys.argv[2] or None)[0]))
"#;

pub(super) struct Collected {
    pub graph: graph::Packed,
    /// What the probe answered in the image, as the graph's run printed it.
    pub image: Value,
    pub proof: Arc<Proof>,
    pub producer: Producer,
    pub runner: RunnerEnvironment,
}

pub(super) enum Listing {
    Pytest(Box<Collected>),
    Js {
        started: Box<HostStarted>,
        /// What the host answered, as text: it is read again only then.
        data: String,
        install: Install,
    },
}

pub(super) struct Kept {
    pub changes: u64,
    /// Before a JS host added what it said of its Node.
    pub ready: Ready,
    pub listing: Listing,
}

/// The packages of a listing. They are read again when it ended, beside what
/// comes next: the next question for that listing waits for them.
pub(super) struct Install {
    project: String,
    before: String,
    after: Option<JoinHandle<Option<String>>>,
}
impl Install {
    /// Call it when the listing ended.
    pub fn of_listing(tree: &WorktreeEnv, project: String, before: String) -> Option<Self> {
        let (root, dir) = (tree.root().to_owned(), project.clone());
        let read = move || installed(&root, &dir);
        Some(Self {
            project,
            before,
            after: Some(thread::Builder::new().spawn(read).ok()?),
        })
    }

    /// Whether they are the same `now`, and were so when the listing ended.
    fn stands(&mut self, now: Option<&String>) -> bool {
        let after = self.after.take();
        after.is_none_or(|t| t.join().ok().flatten().as_ref() == Some(&self.before))
            && now == Some(&self.before)
    }
}

fn listing(data: &str) -> io::Result<Vec<Value>> {
    match squeal_json::parse(data) {
        Ok(Value::Array(frames)) => Ok(frames),
        _ => Err(io::Error::other("unreadable kept listing")),
    }
}

/// The fingerprint of the packages that a project in this directory uses. None
/// while they cannot be read, as during an install: then nothing is kept.
pub(super) fn installed(root: &Path, project: &str) -> Option<String> {
    let source = DiskInstall::new(root).ok()?;
    let found = Fingerprints::default().of(&source, project).ok()?;
    source.finish().ok()?;
    Some(found)
}

/// The same, read while `look` asks the container.
pub(super) fn beside_look<T>(
    tree: &WorktreeEnv,
    project: &str,
    look: impl FnOnce() -> T,
) -> (T, Option<String>) {
    thread::scope(|threads| {
        let read = threads.spawn(|| installed(tree.root(), project));
        (look(), read.join().unwrap())
    })
}

pub(super) fn same(a: &Ready, b: &Ready) -> bool {
    a.id == b.id
        && a.launch_stamp == b.launch_stamp
        && a.image.id == b.image.id
        && a.key.descriptor == b.key.descriptor
        && a.program == b.program
}

impl Target {
    /// The kept listing, if nothing moved since `changes`.
    pub(super) fn again(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        dir: &Path,
        changes: Option<u64>,
        kept: &mut Kept,
    ) -> io::Result<Option<(Discovery, Selection)>> {
        if changes != Some(kept.changes) {
            return Ok(None);
        }
        match &mut kept.listing {
            Listing::Pytest(last) => {
                // The probe reads the packages of the image and of the mount.
                // The host cannot see all that it reads (032-736).
                if !self.answers_as(tree, runner, dir, &last.producer, &last.image, &kept.ready)? {
                    return Ok(None);
                }
                let graph = last.graph.unpack();
                Ok(Some((
                    graph.discovery(last.producer.clone(), last.runner.clone()),
                    Selection {
                        ready: kept.ready.clone(),
                        pytest: Some(last.proof.clone()),
                    },
                )))
            }
            Listing::Js {
                started,
                data,
                install,
            } => {
                let (ready, now) = beside_look(tree, &install.project, || {
                    runner.preflight_cancellable("node", Some(&self.stop))
                });
                let ready = ready.map_err(refused)?;
                if ready.program.is_none()
                    || !same(&ready, &kept.ready)
                    || !install.stands(now.as_ref())
                {
                    return Ok(None);
                }
                let (discovery, ready) = self.js_listing(tree, ready, started, listing(data)?)?;
                Ok(Some((
                    discovery,
                    Selection {
                        ready,
                        pytest: None,
                    },
                )))
            }
        }
    }

    fn answers_as(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        dir: &Path,
        producer: &Producer,
        image: &Value,
        ready: &Ready,
    ) -> io::Result<bool> {
        let p = python::project(&self.project)?;
        let config =
            squeal_hosts::pytest::environment::find_config(tree.root(), &p.directory(tree)?)?;
        let config = match &config {
            Some(c) => text(c.path.strip_prefix(tree.root()).map_err(io::Error::other)?)?,
            None => "",
        };
        let scratch = RunLogs::create(&dir.join("logs"))?;
        let overlay = scratch.path.join("env");
        let out = scratch.path.join("probe.out");
        let result = (|| {
            fs::write(
                &overlay,
                squeal_json::to_string(&graph::overlay(&p, &Slot::new(&producer.env, 1))),
            )?;
            let mut batch = Batch::new(
                pytest::command(tree, &p)?,
                out.clone(),
                scratch.path.join("probe.err"),
                self.budget,
            );
            batch.args = vec![
                "-I".into(),
                "-S".into(),
                "-c".into(),
                format!("{}{ASK}", include_str!("probe.py")),
                text(&overlay)?.into(),
                config.into(),
            ];
            // Both compare the target, the image and the key with the last
            // selection. The full listing tells why it cannot be asked.
            let stop = Some(&*self.stop);
            let (key, said) = match runner.ask(&batch, stop) {
                Ok(Some((now, said))) => (now.key, said),
                Ok(None) => match runner.run_batch(&batch, stop) {
                    Ok(r) if r.cleanup_error.is_none() && r.outcome == HostOutcome::Pass => {
                        (r.key, fs::read_to_string(&out)?)
                    }
                    _ => return Ok(false),
                },
                Err(_) => return Ok(false),
            };
            if key.descriptor != ready.key.descriptor {
                return Ok(false);
            }
            let said = squeal_json::parse(said.trim());
            Ok(said.is_ok_and(|said| said == *image))
        })();
        scratch.cleanup()?;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They moved while the container was asked, and moved back later: what
    /// it listed can be of both.
    #[test]
    fn packages_that_only_moved_during_a_listing_do_not_stand() {
        let install = |after: Option<&'static str>| Install {
            project: String::new(),
            before: "a".into(),
            after: Some(thread::spawn(move || after.map(str::to_owned))),
        };
        let a = "a".to_owned();
        for moved in [Some("b"), None] {
            assert!(!install(moved).stands(Some(&a)));
        }
        let mut same = install(Some("a"));
        assert!(same.stands(Some(&a)));
        assert!(same.stands(Some(&a)));
        assert!(!same.stands(Some(&"b".to_owned())));
        assert!(!same.stands(None));
    }
}
