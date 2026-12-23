//! A deterministic provider inspects the connection at every external boundary.
use super::*;
use std::collections::BTreeMap;
#[derive(Default)]
struct Probe {
    calls: usize,
    timeout_keys: Vec<Option<String>>,
    timeout_until: usize,
    grow: bool,
    fail: bool,
    unobserved: bool,
    hung: bool,
    held: Option<LintHeld>,
    late: bool,
}
struct Checking {
    store: Option<SharedLintStore>,
    probe: Arc<Mutex<Probe>>,
}
impl Checking {
    fn free(&self) -> std::sync::MutexGuard<'_, LintStore> {
        let db = self
            .store
            .as_ref()
            .unwrap()
            .try_lock()
            .expect("provider called under the store mutex");
        assert!(
            db.connection().is_autocommit(),
            "provider called in a transaction"
        );
        db
    }
    fn declaration() -> LintDeclaration {
        LintDeclaration {
            tool: LintTool::Eslint,
            tool_version: "10".into(),
            provider_version: 6,
            config_files: vec![],
        }
    }
}
impl LintProvider for Checking {
    fn use_lint_store(&mut self, db: SharedLintStore) {
        self.store = Some(db);
        drop(self.free());
    }
    fn open(&mut self, _: ObjectFormat) -> Result<LintDeclaration, LintOff> {
        drop(self.free());
        if self.probe.lock().unwrap().hung {
            return Err(LintOff {
                off: "timed out after 1 s".into(),
            });
        }
        Ok(Self::declaration())
    }
    fn refresh(&mut self, _: LintRefresh) -> Result<LintSnapshot, LintOff> {
        drop(self.free());
        let probe = self.probe.lock().unwrap();
        let mut environment = LintEnvironment::default();
        if !probe.late
            && let Some(h) = &probe.held
        {
            environment.held.insert("data".into(), h.clone());
        }
        Ok(LintSnapshot {
            declaration: Self::declaration(),
            environment,
        })
    }
    fn inputs(&mut self, paths: &[String]) -> Result<BTreeMap<String, LintFileInputs>, String> {
        drop(self.free());
        Ok(paths
            .iter()
            .map(|p| {
                (
                    p.clone(),
                    LintFileInputs {
                        config: "{}".into(),
                        whole_program: self.probe.lock().unwrap().grow,
                    },
                )
            })
            .collect())
    }
    fn lint(&mut self, files: &[LintFile]) -> Result<LintRunReport, LintOff> {
        assert!(files.len() <= 16);
        let timeout = self.free().meta("lint-timeouts:w").unwrap();
        let mut probe = self.probe.lock().unwrap();
        probe.timeout_keys.push(timeout);
        probe.calls += 1;
        let mut report = LintRunReport::default();
        if let Some(h) = &probe.held {
            report.environment.held.insert("data".into(), h.clone());
        }
        if probe.grow {
            report.environment.program.push("outside.ts".into());
        }
        for f in files {
            if probe.unobserved {
                report.environment.held.insert(
                    f.path.clone(),
                    LintHeld {
                        unobserved: true,
                        ..Default::default()
                    },
                );
            }
            let answer = if probe.calls <= probe.timeout_until {
                LintFileResult::Unknown {
                    unknown: "timeout".into(),
                    timed_out: true,
                }
            } else if probe.fail {
                LintFileResult::Findings(vec![LintFinding {
                    rule: None,
                    message: "bad".into(),
                    line: 1,
                    column: 1,
                    severity: LintSeverity::Error,
                    line_hash: line_hash(&f.text),
                }])
            } else {
                LintFileResult::Findings(vec![])
            };
            report.results.insert(f.path.clone(), answer);
        }
        Ok(report)
    }
    fn close(&mut self) {
        drop(self.free());
        self.store = None;
    }
}
struct Fixture {
    pass: LintPass<Checking>,
    db: SharedLintStore,
    probe: Arc<Mutex<Probe>>,
    rev: LintRevision,
    dir: tempfile::TempDir,
}
fn setup(probe: Probe) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("a.js"), "1;").unwrap();
    let rev = revision(root, 1, &["a.js"], "a.js");
    let probe = Arc::new(Mutex::new(probe));
    let db = store(root);
    let p = Checking {
        store: None,
        probe: probe.clone(),
    };
    let pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        db.clone(),
        p,
    );
    Fixture {
        pass,
        db,
        probe,
        rev,
        dir,
    }
}
impl Fixture {
    fn state(&self) -> LintKnownState {
        self.db
            .lock()
            .unwrap()
            .states("w", Default::default())
            .unwrap()
            .remove(0)
    }
    fn run(&mut self) -> LintPassReport {
        self.pass.run(&self.rev, &policy()).unwrap()
    }
}
#[test]
fn one_retry_per_key_and_no_guard_or_transaction_across_calls() {
    let mut f = setup(Probe {
        timeout_until: 3,
        ..Default::default()
    });
    assert_eq!(f.run().linted, 1);
    assert_eq!(f.state().outcome, LintOutcome::Unknown);
    assert_eq!(f.run().linted, 0);
    fs::write(f.dir.path().join("a.js"), "2;").unwrap();
    f.rev = revision(f.dir.path(), 2, &["a.js"], "a.js");
    f.run();
    let s = f.state();
    assert_eq!(s.outcome, LintOutcome::Pass);
    let probe = f.probe.lock().unwrap();
    assert_eq!(probe.calls, 4);
    assert!(probe.timeout_keys[0].is_none() && probe.timeout_keys[2].is_none());
    assert_ne!(probe.timeout_keys[1], probe.timeout_keys[3]);
    assert!(
        probe.timeout_keys[3]
            .as_ref()
            .unwrap()
            .contains(&s.judged.unwrap().key)
    );
    assert_eq!(f.db.lock().unwrap().meta("lint-timeouts:w").unwrap(), None);
}
#[test]
fn program_growth_discards_first_answer_and_outside_change_waits_for_idle() {
    let mut f = setup(Probe {
        grow: true,
        ..Default::default()
    });
    let file = f.dir.path().join("outside.ts");
    fs::write(&file, "one").unwrap();
    let r = f.run();
    assert!(r.grew);
    assert_eq!(r.linted, 1);
    assert_eq!(f.probe.lock().unwrap().calls, 2);
    let before = f.state().judged.unwrap().key;
    assert_eq!(
        f.db.lock()
            .unwrap()
            .connection()
            .query_row("SELECT count(*) FROM results", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    fs::write(file, "two").unwrap();
    f.rev.idle_in = 100;
    assert_eq!(f.run().wake_at, Some(1100));
    assert!(f.state().stale);
    f.rev.idle_in = 0;
    f.probe.lock().unwrap().fail = true;
    assert_eq!(f.run().transitions, 1);
    assert_ne!(f.state().judged.unwrap().key, before);
}
#[test]
fn unobserved_bytes_never_become_a_pass() {
    let mut f = setup(Probe {
        unobserved: true,
        ..Default::default()
    });
    f.run();
    assert_eq!(f.state().outcome, LintOutcome::Unknown);
    assert!(f.state().judged.is_none());
    assert!(f.state().reason.unwrap().contains("cannot hash"));
}
#[test]
fn commit_release_is_news_but_request_and_pause_are_quiet() {
    for moment in [
        LintMoment::Commit,
        LintMoment::Manual,
        LintMoment::Pause,
        LintMoment::Stop,
    ] {
        let mut f = setup(Probe {
            fail: true,
            ..Default::default()
        });
        let mut lint = policy();
        lint.groups.push(LintGroup {
            name: "review".into(),
            tools: vec![LintTool::Eslint],
            at: moment,
        });
        f.rev.pause_in = 200;
        let r = f.pass.run(&f.rev, &lint).unwrap();
        assert_eq!(r.linted, 0);
        assert_eq!(f.state().outcome, LintOutcome::Pending);
        match moment {
            LintMoment::Commit => release(&f.db.lock().unwrap(), "w", &f.rev.files).unwrap(),
            LintMoment::Manual => {
                let db = f.db.lock().unwrap();
                let request =
                    |only| release_lint_group(&db, &lint, "w", "review", &f.rev, only).unwrap();
                assert_eq!(request(Some(&[])), 0);
                assert_eq!(request(None), 1);
            }
            _ => {
                assert_eq!(r.wake_at, Some(1200));
                f.rev.pause_in = 0;
            }
        }
        let r = f.pass.run(&f.rev, &lint).unwrap();
        assert_eq!(r.linted, 1);
        assert_eq!(r.transitions, usize::from(moment == LintMoment::Commit));
        f.pass.run(&f.rev, &lint).unwrap();
        assert_eq!(
            f.db.lock().unwrap().last_id("w").unwrap(),
            r.transitions as i64
        );
    }
}
#[test]
fn load_budget_moves_to_pending_then_unknown_without_going_off() {
    let mut f = setup(Probe::default());
    f.run();
    f.pass.close();
    f.probe.lock().unwrap().hung = true;
    assert_eq!(f.run().wake_at, Some(2000));
    assert_eq!(f.state().outcome, LintOutcome::Pending);
    let r = f.run();
    assert!(r.failed.is_some() && r.off.is_none());
    assert_eq!(f.state().outcome, LintOutcome::Unknown);
    f.probe.lock().unwrap().hung = false;
    assert!(f.run().failed.is_some());
    f.rev = revision(f.dir.path(), 2, &["a.js"], "package.json");
    assert_eq!(f.run().hits, 1);
    assert_eq!(f.state().outcome, LintOutcome::Pass);
}

#[test]
fn a_link_substituted_during_capacity_wait_never_reaches_the_provider() {
    let mut f = setup(Probe::default());
    f.rev.refused = Some(LintGate {
        pending: false,
        limit: 1.,
        busy: None,
        cause: LintWaitCause::Queue,
    });
    assert!(f.run().wake_at.is_some());
    let file = f.dir.path().join("a.js");
    fs::remove_file(&file).unwrap();
    fs::write(f.dir.path().join("same"), "1;").unwrap();
    std::os::unix::fs::symlink("same", file).unwrap();
    f.rev.refused = None;
    assert_eq!(f.run().wake_at, None);
    assert_eq!(f.state().outcome, LintOutcome::Unknown);
    assert_eq!(f.probe.lock().unwrap().calls, 0);
}

#[test]
fn unlisted_held_bytes_are_required_even_when_first_reported_by_lint() {
    for late in [false, true] {
        let mut f = setup(Probe {
            held: Some(LintHeld {
                others: vec![blob_hash(b"rules", ObjectFormat::Sha1)],
                ..Default::default()
            }),
            late,
            ..Default::default()
        });
        let file = f.dir.path().join("data");
        for missing in [true, false] {
            if !missing {
                fs::write(f.dir.path().join("real"), "rules").unwrap();
                std::os::unix::fs::symlink("real", &file).unwrap();
            }
            let report = f.run();
            assert_eq!((report.hits, report.linted, report.wake_at), (0, 0, None));
            assert_eq!(f.state().outcome, LintOutcome::Unknown);
            assert!(f.state().judged.is_none());
        }
        assert_eq!(f.probe.lock().unwrap().calls, if late { 2 } else { 0 });
        fs::remove_file(&file).unwrap();
        fs::write(&file, "rules").unwrap();
        assert_eq!(f.run().linted, 1);
        assert_eq!(f.state().outcome, LintOutcome::Pass);
    }
}
