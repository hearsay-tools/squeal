//! A writer-shaped backend: snapshots cannot write, every job is rolled back
//! once before retrying the very same immutable input.
use super::*;
use rusqlite::{Connection, OpenFlags, Result, TransactionBehavior};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Replay {
    path: PathBuf,
    writer: Mutex<Connection>,
}
impl Replay {
    fn new(dir: &Path) -> Arc<Self> {
        let path = dir.join("lint.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            include_str!("../../../../../../test/contracts/store/schema.sql")
                .split_once("-- database: lint.sqlite")
                .unwrap()
                .1,
        )
        .unwrap();
        db.pragma_update(None, "user_version", LINT_SCHEMA_VERSION)
            .unwrap();
        Arc::new(Self {
            writer: Mutex::new(db),
            path,
        })
    }
}
impl LintBackend for Replay {
    fn snapshot(&self, read: LintQuery<'_>) -> Result<()> {
        // A provider or reentrant write would fail try_lock during this read.
        let _guard = self.writer.try_lock().unwrap();
        let mut reader = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let tx = reader.transaction()?;
        read(&tx)?;
        tx.commit()
    }
    fn commit(&self, batch: LintBatch) -> Result<()> {
        fn job(
            batch: LintBatch,
        ) -> impl Fn(&rusqlite::Transaction<'_>) -> Result<()> + Send + 'static {
            move |tx| batch.apply(tx)
        }
        let apply = job(batch);
        let mut writer = self.writer.try_lock().unwrap();
        let before = dump(&self.path);
        let tx = writer.transaction_with_behavior(TransactionBehavior::Immediate)?;
        apply(&tx)?;
        tx.rollback()?;
        assert_eq!(dump(&self.path), before);
        let tx = writer.transaction_with_behavior(TransactionBehavior::Immediate)?;
        apply(&tx)?;
        tx.commit()
    }
}

pub(in crate::lint) fn parity<P: LintProvider>(
    root: &Path,
    config: &str,
    tool: LintTool,
    provider: impl Fn() -> P,
) {
    let scratch = tempfile::tempdir().unwrap();
    let standalone = store(scratch.path());
    let expected = standalone.lock().unwrap().path().to_owned();
    let other = tempfile::tempdir().unwrap();
    let backend = Replay::new(other.path());
    let opts = || LintPassOptions::new(root, "w", tool, ObjectFormat::Sha1, 26);
    let mut reference = LintPass::new(opts(), standalone, provider());
    let mut pass = LintPass::with_backend(opts(), backend.clone(), provider());
    for (i, text) in ["1;", "debugger;", "1;"].into_iter().enumerate() {
        fs::write(root.join("a.js"), text).unwrap();
        let rev = revision(root, i as i64 + 1, &[config, "a.js"], "a.js");
        let baseline = reference.run(&rev, &policy()).unwrap();
        let report = pass.run(&rev, &policy()).unwrap();
        assert_eq!(report.linted, usize::from(i != 2), "{report:?}");
        assert_eq!(report.hits, usize::from(i == 2));
        assert_eq!(report.transitions, usize::from(i > 0));
        assert_eq!(report.linted, baseline.linted);
        assert_eq!(dump(&backend.path), dump(&expected));
    }
    let rows = dump(&backend.path);
    assert!(rows.iter().any(|row| row.contains("no-debugger")));
    if tool == LintTool::Oxlint {
        let key = format!("oxlint.cache:{}", root.display());
        let raw = backend.cache_read(&key).unwrap();
        assert_eq!(
            squeal_json::parse(&raw).unwrap()["linted"]["a.js"].as_bool(),
            Some(true)
        );
    }
    pass.close();
    assert!(backend.writer.try_lock().unwrap().is_autocommit());
}

struct Probe {
    backend: Arc<Replay>,
    closed: Arc<AtomicUsize>,
}
impl Probe {
    fn outside_sql(&self) {
        assert!(self.backend.writer.try_lock().unwrap().is_autocommit());
    }
    fn declaration(&self) -> LintDeclaration {
        self.outside_sql();
        LintDeclaration {
            tool: LintTool::Eslint,
            tool_version: "10".into(),
            provider_version: 6,
            config_files: vec![],
        }
    }
}
impl LintProvider for Probe {
    fn open(&mut self, _: ObjectFormat) -> std::result::Result<LintDeclaration, LintOff> {
        Ok(self.declaration())
    }
    fn refresh(&mut self, _: LintRefresh) -> std::result::Result<LintSnapshot, LintOff> {
        Ok(LintSnapshot {
            declaration: self.declaration(),
            environment: Default::default(),
        })
    }
    fn inputs(
        &mut self,
        paths: &[String],
    ) -> std::result::Result<BTreeMap<String, LintFileInputs>, String> {
        self.outside_sql();
        Ok(paths
            .iter()
            .map(|p| {
                (
                    p.clone(),
                    LintFileInputs {
                        config: "{}".into(),
                        whole_program: false,
                    },
                )
            })
            .collect())
    }
    fn lint(&mut self, files: &[LintFile]) -> std::result::Result<LintRunReport, LintOff> {
        self.outside_sql();
        assert!(files.len() <= 16);
        Ok(LintRunReport {
            results: files
                .iter()
                .map(|f| (f.path.clone(), LintFileResult::Findings(vec![])))
                .collect(),
            ..Default::default()
        })
    }
    fn close(&mut self) {
        self.outside_sql();
        self.closed.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn only_committed_parts_advance_and_a_failed_job_closes_the_provider() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let backend = Replay::new(root);
    let closed = Arc::new(AtomicUsize::new(0));
    let probe = Probe {
        backend: backend.clone(),
        closed: closed.clone(),
    };
    let mut pass = LintPass::with_backend(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        backend.clone(),
        probe,
    );
    let names: Vec<_> = (0..17).map(|i| format!("{i}.js")).collect();
    for path in &names {
        fs::write(root.join(path), "1;").unwrap();
    }
    let paths = names.iter().map(String::as_str).collect::<Vec<_>>();
    let policy = LintPolicy {
        include: vec!["*.js".into()],
        ..policy()
    };
    let mut rev = revision(root, 1, &paths, "0.js");
    rev.refused = Some(LintGate {
        pending: false,
        busy: None,
        limit: 1.,
        cause: LintWaitCause::Queue,
    });
    assert_eq!(pass.run(&rev, &policy)?.wake_at, Some(3000));
    rev.refused = None;
    let result = pass.run_until(&rev, &policy, || {
        assert!(backend.writer.try_lock().unwrap().is_autocommit());
        true
    })?;
    assert!(result.interrupted);
    assert_eq!(result.linted, 16);
    let before = dump(&backend.path);
    // Fail after a result insert but before publication of its state.
    backend.writer.lock().unwrap().execute_batch(
        "CREATE TEMP TRIGGER reject_state BEFORE UPDATE ON states
         BEGIN SELECT RAISE(ABORT, 'rejected'); END",
    )?;
    let error = pass.run(&rev, &policy).unwrap_err();
    assert!(error.to_string().contains("rejected"), "{error}");
    assert_eq!(dump(&backend.path), before);
    assert_eq!(closed.load(Ordering::SeqCst), 1);
    backend
        .writer
        .lock()
        .unwrap()
        .execute_batch("DROP TRIGGER reject_state")?;
    let last = pass.run(&rev, &policy)?;
    assert_eq!((last.hits, last.linted), (0, 1));
    pass.close();
    drop(pass);
    assert_eq!(closed.load(Ordering::SeqCst), 2);
    Ok(())
}
