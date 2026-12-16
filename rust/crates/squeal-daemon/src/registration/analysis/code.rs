use super::*;
use rustix::fs::{Mode, OFlags, open, openat};
use squeal_code_pass::{
    crap::{Condition, Loader, Pending, Step, Unknown},
    pass::{self, Pass, Read, Source},
};
use squeal_json::{JsString, Value};
use std::{fs::File, io::Read as _, path::Path};

#[derive(Default)]
pub(super) struct Code {
    pass: Option<Pass>,
    sources: sources::Sources,
    disabled: bool,
}

// Pin each ancestor, not just the leaf. The size limit still applies if the
// file grows between ledger observation and this read.
fn read(root: &Path, path: &str, limit: i64) -> Read {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let mut at = match open(root, flags | OFlags::DIRECTORY, Mode::empty()) {
        Ok(fd) => fd,
        Err(_) => return Read::Moved,
    };
    let mut parts = path.split('/').peekable();
    while let Some(name) = parts.next() {
        if matches!(name, "" | "." | "..") {
            return Read::Link;
        }
        let flags = if parts.peek().is_some() {
            flags | OFlags::DIRECTORY
        } else {
            flags
        };
        at = match openat(at, name, flags, Mode::empty()) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::LOOP | rustix::io::Errno::NOTDIR) => return Read::Link,
            Err(rustix::io::Errno::NOENT) => return Read::Moved,
            Err(e) => return Read::Failed(e.to_string()),
        };
    }
    let file = File::from(at);
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Read::Link;
    }
    let mut bytes = vec![];
    match file.take(limit as u64 + 1).read_to_end(&mut bytes) {
        Ok(_) => Read::Bytes(bytes),
        Err(e) => Read::Failed(e.to_string()),
    }
}
fn patterns(v: &Value) -> Vec<JsString> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_js_str().unwrap().clone())
        .collect()
}
impl Consumer for Code {
    fn run(&mut self, db: &Arc<Backend>, input: &Input) -> io::Result<Progress> {
        let p = &input.policy.policy;
        let cp = squeal_policy::Policy::from_settled(p).complexity;
        if !cp.enabled {
            self.disabled = true;
            self.pass = None;
            self.sources = Default::default();
            return Ok(Progress::default());
        }
        let c = p.get("complexity").unwrap();
        let policy = pass::Policy {
            threshold: cp.threshold as i64,
            max_file_bytes: cp.max_file_bytes as i64,
            include: patterns(&c["include"]),
            exclude: patterns(&c["exclude"]),
            coverage_exclude: patterns(&p.get("coverage").unwrap()["exclude"]),
        };
        self.sources.update(db, input)?;
        let pass = self
            .pass
            .get_or_insert_with(|| Pass::new(&db.id, input.format));
        pass.switched_on |= std::mem::take(&mut self.disabled);
        for (path, revision) in &self.sources.changes {
            pass.update(
                path,
                input.files.get(path).map(|f| Source {
                    blob: f.blob.clone(),
                    size: f.size,
                    ignored: self.sources.ignored.contains(path),
                }),
                *revision,
            );
            if self.sources.committed.contains(path) {
                pass.committed(path);
            }
        }
        let at = epoch()?;
        let cursor = db.read(|tx| pass.read(tx))?;
        let plan = pass
            .plan(cursor, &policy, input.revision, at)
            .map_err(io::Error::other)?;
        let snapshot = db.read(|tx| plan.read(tx))?;
        let batch = snapshot
            .compute(|name| {
                if db.stale() {
                    Read::Moved
                } else {
                    read(input.env.root(), name, policy.max_file_bytes)
                }
            })
            .map_err(io::Error::other)?;
        let mut status = Progress::default();
        if let Some(batch) = batch {
            let batch = Arc::new(batch);
            for i in 0..batch.stages() {
                let b = batch.clone();
                db.write(move |tx| b.stage(tx, i))?;
            }
            let b = batch.clone();
            db.write(move |tx| b.publish(tx))?;
            pass.ack(&batch);
            status.wake_at = if batch.needs_refresh() {
                Some(at + 250)
            } else {
                batch.report().retry_at
            };
            status.pending = status.wake_at.is_some();
        }
        self.sources.ack();
        coverage(db, input, at, policy.coverage_exclude)?;
        status.fail = db.read(|tx| {
            tx.query_row(
                "SELECT count(*) FROM states WHERE worktree_id=? AND outcome='fail'",
                [&db.id],
                |r| r.get(0),
            )
        })?;
        Ok(status)
    }
}

fn coverage(db: &Backend, input: &Input, at: i64, exclude: Vec<JsString>) -> io::Result<()> {
    let p = &input.policy.policy;
    let cov = p.get("coverage").unwrap();
    let crap = p.get("crap").unwrap();
    let threshold = match crap["threshold"] {
        Value::Real(n) => n,
        Value::Int(n) => n as f64,
        _ => unreachable!(),
    };
    let mut step = Step::new(&db.id, input.revision, at, threshold);
    let enabled = cov["enabled"].as_bool() == Some(true);
    step.crap = enabled && crap["enabled"].as_bool() == Some(true);
    step.uncovered = enabled && cov["untested"].as_bool() == Some(true);
    step.children = cov["children"].as_bool() == Some(true);
    step.exclude = exclude;
    step.listed = input.listed;
    for test in &input.tests {
        let Some(paths) = &test.imports else {
            step.without_imports += 1;
            step.listed = false;
            continue;
        };
        let condition = if !test.keyed {
            Condition::Unknown(Unknown::Unkeyed)
        } else if test.runner != Kind::Vitest {
            Condition::Unknown(Unknown::NoRecord)
        } else if !test.current {
            Condition::Pending(Pending::Run)
        } else if test.skipped {
            Condition::Unknown(Unknown::Skipped)
        } else {
            Condition::Ready(&test.key)
        };
        for path in paths.iter() {
            step.loaders.entry(path).or_default().push(Loader {
                project: &test.project,
                test_path: &test.path,
                condition,
                runner: Some(test.runner.name()),
            });
        }
    }
    let cursor = db.read(|tx| step.read(tx))?;
    let plan = cursor.plan().map_err(io::Error::other)?;
    let snapshot = db.read(|tx| plan.read(tx))?;
    let batch = Arc::new(snapshot.compute().map_err(io::Error::other)?);
    for i in 0..batch.stages() {
        let b = batch.clone();
        db.write(move |tx| b.stage(tx, i))?;
    }
    db.write(move |tx| batch.publish(tx))
}
