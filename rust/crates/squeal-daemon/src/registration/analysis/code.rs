use super::*;
use rustix::fs::{Mode, OFlags, open, openat};
use squeal_code_pass::{
    crap::{self, Condition, Loader, Memory, Pending, Step, Unknown},
    pass::{self, Pass, Read, Source},
};
use squeal_json::{JsString, Value};
use std::{
    fs::File,
    io::Read as _,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

/// One cursor per owner, sampled before queuing the lane, never on reply.
/// A commit racing either of the CRAP snapshots must remain outstanding.
pub(super) struct Coverage {
    committed: Arc<AtomicU64>,
    queued: u64,
}
impl Coverage {
    pub fn new(committed: Arc<AtomicU64>) -> Self {
        Self {
            committed,
            queued: 0,
        }
    }
    pub fn follow_up(&mut self, status: Progress) -> bool {
        // A newly queued pass has no revision until it answers. Pending
        // *with* a revision can mean it is waiting for this very record.
        (status.revision.is_some() || status.problem) && self.take()
    }
    /// Records came that no queued pass has read.
    pub fn newer(&self) -> bool {
        self.committed.load(Ordering::Acquire) != self.queued
    }
    pub fn take(&mut self) -> bool {
        let current = self.committed.load(Ordering::Acquire);
        std::mem::replace(&mut self.queued, current) != current
    }
}

/// How long a current result may wait for its record, from when it was
/// recorded: `RECORD_WAIT_MS` of stable, the sum of its `RESULT_WAITS_MS`.
const RECORD_WAIT_MS: i64 = 250 + 1_000 + 5_000 + 30_000;
/// And so much more each time, while records are being made: `BUSY_RECHECK_MS` of stable.
const BUSY_RECHECK_MS: i64 = 5_000;

fn wait_until(recorded_at: i64, now: i64, busy: bool) -> i64 {
    let until = recorded_at + RECORD_WAIT_MS;
    if busy && until <= now {
        now + BUSY_RECHECK_MS
    } else {
        until
    }
}

#[derive(Default)]
pub(super) struct Code {
    pass: Option<Pass>,
    sources: sources::Sources,
    disabled: bool,
    retry_at: Option<i64>,
    /// Of the coverage step.
    memory: Memory,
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
/// The clone's counts, which the pass shares with the other worktrees.
pub(super) struct Counts<'a>(pub &'a Backend);
impl pass::Shelf for Counts<'_> {
    fn read(
        &mut self,
        look: &mut dyn FnMut(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<()> {
        // What it counted is stored. The next pass goes on from there.
        if self.0.stale() {
            return Err(shelf(io::ErrorKind::Interrupted.into()));
        }
        self.0.read(|tx| look(tx)).map_err(shelf)
    }
    fn write(&mut self, counts: pass::Shelved) -> rusqlite::Result<()> {
        self.0
            .write_always(move |tx| counts.apply(tx))
            .map_err(shelf)
    }
}
fn shelf(e: io::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(e))
}
fn patterns(v: &Value) -> Vec<JsString> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_js_str().unwrap().clone())
        .collect()
}
impl Consumer for Code {
    fn rest(&mut self) {
        self.memory = Memory::default();
    }
    fn run(&mut self, db: &Arc<Backend>, input: &Input) -> io::Result<Progress> {
        let p = &input.policy.policy;
        let cp = squeal_policy::Policy::from_settled(p).complexity;
        if !cp.enabled {
            self.retry_at = None;
            self.disabled = true;
            self.pass = None;
            self.sources = Default::default();
            self.rest();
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
            .compute(
                |name| {
                    if db.stale() {
                        Read::Moved
                    } else {
                        read(input.env.root(), name, policy.max_file_bytes)
                    }
                },
                &mut Counts(db),
            )
            .map_err(io::Error::other)?;
        if let Some(batch) = batch {
            let batch = Arc::new(batch);
            for i in 0..batch.stages() {
                let b = batch.clone();
                db.write(move |tx| b.stage(tx, i))?;
            }
            let b = batch.clone();
            db.write(move |tx| b.publish(tx))?;
            self.published(&batch, at, || {
                let b = batch.clone();
                db.write(move |tx| b.cleanup(tx))
            })?;
        } else {
            self.sources.ack();
        }
        let batch = coverage(db, input, at, policy.coverage_exclude, &mut self.memory)?;
        let mut status = db.read(|tx| Progress::code(tx, &db.id))?;
        // A record that may still come is no work of this pass.
        status.pending |= batch.report().counting || self.retry_at.is_some();
        status.wake_at = self.retry_at.into_iter().chain(batch.report().wait).min();
        // Reserved rows cannot change the committed observation. A replacement
        // discards this status and reads the live rows again, never this stage.
        for _ in 0..batch.cleanups() {
            let b = batch.clone();
            if let Err(e) = db.write(move |tx| b.cleanup(tx)) {
                // Backend logs and fences a broken writer; never replay the step.
                status.problem = e.kind() != io::ErrorKind::Interrupted;
                break;
            }
        }
        Ok(status)
    }
}

impl Code {
    fn published(
        &mut self,
        batch: &pass::Batch,
        at: i64,
        mut cleanup: impl FnMut() -> io::Result<()>,
    ) -> io::Result<()> {
        self.pass.as_mut().unwrap().ack(batch);
        self.retry_at = match (batch.needs_refresh(), batch.report().retry_at) {
            (true, Some(deadline)) => Some(deadline.min(at + 250)),
            (true, None) => Some(at + 250),
            (false, deadline) => deadline,
        };
        self.sources.ack();
        for _ in 0..batch.cleanups() {
            cleanup()?;
        }
        Ok(())
    }
}

fn coverage(
    db: &Backend,
    input: &Input,
    at: i64,
    exclude: Vec<JsString>,
    memory: &mut Memory,
) -> io::Result<Arc<crap::Batch>> {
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
    step.names = input.names.clone();
    for test in &input.tests {
        let Some(walk) = &test.imports else {
            step.without_imports += 1;
            step.listed = false;
            continue;
        };
        let condition = if !test.keyed {
            Condition::Unknown(Unknown::Unkeyed)
        } else if !test.runner.records_coverage() {
            Condition::Unknown(Unknown::NoRecord)
        } else if !test.current {
            Condition::Pending(Pending::Run)
        } else if test.skipped {
            Condition::Unknown(Unknown::Skipped)
        } else {
            Condition::Ready(&test.key)
        };
        step.tests.push(Loader {
            project: &test.project,
            test_path: &test.path,
            condition,
            until: (test.recorded_at).map(|then| wait_until(then, at, db.busy())),
            runner: Some(test.runner.name()),
            walk: walk.clone(),
        });
    }
    if !enabled {
        *memory = Memory::default();
    }
    let cursor = db.read(|tx| step.read(memory, tx))?;
    let plan = cursor.plan(memory);
    let snapshot = db.read(|tx| plan.read(tx))?;
    let batch = Arc::new(snapshot.compute().map_err(io::Error::other)?);
    for i in 0..batch.stages() {
        let b = batch.clone();
        db.write(move |tx| b.stage(tx, i))?;
    }
    let b = batch.clone();
    db.write(move |tx| b.publish(tx))?;
    Ok(batch)
}

/// The numbers of `crap/loaders.ts` in stable.
#[test]
fn a_record_is_waited_for_as_long_as_in_stable() {
    let until = 1_000 + 36_250;
    for now in [1_000, until - 1, until, until + 1] {
        assert_eq!(wait_until(1_000, now, false), until);
    }
    assert_eq!(wait_until(1_000, until - 1, true), until);
    assert_eq!(wait_until(1_000, until, true), until + 5_000);
}

#[test]
fn coverage_commits_between_crap_reads_survive_a_dropped_ticket_and_coalesce() {
    use crate::{
        journal::fence,
        writer::{Job, Priority, Writers},
    };
    use std::os::unix::fs::DirBuilderExt;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("repo");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Code);
    let generation = Arc::new(AtomicU64::default());
    let mut peer = Coverage::new(generation.clone());
    let mut progress = Progress {
        pending: true,
        ..Default::default()
    };
    assert!(!peer.take());
    let step = Step::new("peer", 0, 1, 4.);
    let mut memory = Memory::default();
    let cursor =
        writer::snapshot(&scratch, StoreKind::Code, |tx| step.read(&mut memory, tx)).unwrap();
    // Two accepted jobs, then a duplicate which rolls back. The producer
    // retires without collecting any replies, while the peer holds its cursor.
    for key in ["a", "b", "b"] {
        let job = Job::new("producer", Priority::Ledger, move |tx| {
            tx.execute("INSERT INTO coverage VALUES(?,4,x'',1)", [key])?;
            Ok(())
        })
        .signal_commit(&generation);
        drop(writer.submit(job).unwrap());
    }
    fence(&writer, "producer").unwrap();
    assert_eq!(generation.load(Ordering::Acquire), 2);
    assert!(!peer.follow_up(progress));
    let plan = cursor.plan(&mut memory);
    writer::snapshot(&scratch, StoreKind::Code, |tx| plan.read(tx)).unwrap();
    progress.revision = Some(0);
    assert!(peer.follow_up(progress));
    assert!(!peer.follow_up(progress));
}

#[test]
fn replacement_at_cleanup_keeps_the_same_revision_wake() {
    use squeal_code_pass::store::Store;
    for (read, wake) in [(Read::Failed("broken".into()), 5000), (Read::Moved, 250)] {
        let tmp = tempfile::tempdir().unwrap();
        let db = Store::create_scratch(tmp.path()).unwrap();
        let mut code = Code::default();
        let pass = code.pass.insert(Pass::new("w", ObjectFormat::Sha1));
        let bytes = b"function f() {}";
        pass.update("foo.ts", Some(Source::bytes(bytes, ObjectFormat::Sha1)), 1);
        // A failed read alone no longer stages a file row. Leave one state
        // to clean up, so replacing the lane can still interrupt that job.
        let sibling = b"function g() {}";
        pass.update("ok.ts", Some(Source::bytes(sibling, ObjectFormat::Sha1)), 1);
        let policy = pass::Policy::default();
        let tx = db.connection().unchecked_transaction().unwrap();
        let cursor = pass.read(&tx).unwrap();
        let snapshot = pass.plan(cursor, &policy, 1, 0).unwrap().read(&tx).unwrap();
        tx.commit().unwrap();
        let mut read = Some(read);
        let batch = snapshot
            .compute(
                |path| match path {
                    "foo.ts" => read.take().unwrap(),
                    "ok.ts" => Read::Bytes(sibling.to_vec()),
                    _ => panic!("unexpected path: {path}"),
                },
                &mut &db,
            )
            .unwrap()
            .unwrap();
        let tx = db.connection().unchecked_transaction().unwrap();
        for i in 0..batch.stages() {
            batch.stage(&tx, i).unwrap();
        }
        batch.publish(&tx).unwrap();
        tx.commit().unwrap();
        // Backend::write refuses the first cleanup job after Lane::replace.
        let err = code
            .published(&batch, 0, || Err(io::ErrorKind::Interrupted.into()))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert_eq!(code.retry_at, Some(wake));
        let pass = code.pass.as_mut().unwrap();
        if !batch.needs_refresh() {
            assert!(
                pass.run(&db, &policy, 1, 1, |_| panic!())
                    .unwrap()
                    .is_none()
            );
        }
        let retried = pass
            .run(&db, &policy, 1, wake, |_| Read::Bytes(bytes.to_vec()))
            .unwrap()
            .unwrap();
        assert_eq!(retried.counted, 1);
    }
}
