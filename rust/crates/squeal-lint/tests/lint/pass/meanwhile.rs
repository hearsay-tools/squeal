//! 032-1225: what a pass keeps of a lint call when something was written while
//! the tool ran. `../during` runs inside the call of the script tool.
use super::starts::{CONFIG, TOOL, Tree, every};
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

fn names() -> Vec<String> {
    (0..20).map(|i| format!("f{i:03}.js")).collect()
}
fn outcomes(db: &SharedLintStore, outcome: LintOutcome) -> Vec<String> {
    let db = db.lock().unwrap();
    let states = db.states("w", Default::default()).unwrap();
    let states = states.into_iter().filter(|s| s.outcome == outcome);
    states.map(|s| s.check.path).collect()
}
/// Another text is there while the tool runs, and the old one after it.
fn there_and_back(name: &str) -> String {
    format!("cp {name} ../kept; echo '{{}}' > {name}; cat ../kept > {name}")
}

#[test]
fn a_file_that_was_another_one_during_the_call_is_asked_again() {
    let mut t = Tree::of(names(), TOOL, |ox| ox);
    let during = t.dir.path().join("during");
    fs::write(&during, there_and_back("f003.js")).unwrap();
    let report = t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
    assert_eq!((report.failed, report.off), (None, None));
    assert_eq!(report.wake_at, Some(2000));
    assert_eq!(outcomes(&t.db, LintOutcome::Pending), ["f003.js"]);
    assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 19);
    fs::remove_file(during).unwrap();
    let report = t.pass.run(&t.revision(1, &[]), &every()).unwrap();
    assert_eq!((report.linted, report.wake_at), (1, None));
    assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 20);
}

#[test]
fn a_config_that_was_another_one_during_the_call_leaves_no_answer() {
    let mut t = Tree::of(names(), TOOL, |ox| ox);
    let during = t.dir.path().join("during");
    fs::write(&during, there_and_back(CONFIG)).unwrap();
    let report = t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
    assert!(report.failed.unwrap().contains(CONFIG));
    assert_eq!(outcomes(&t.db, LintOutcome::Pass), Vec::<String>::new());
    fs::remove_file(during).unwrap();
    let report = t.pass.run(&t.revision(2, &[CONFIG]), &every()).unwrap();
    assert_eq!((report.linted, report.failed), (20, None));
}

/// The owner of the store has a newer revision, in which `edited` was written.
struct Late {
    db: SharedLintStore,
    late: AtomicBool,
    edited: &'static str,
}
impl LintBackend for Late {
    fn snapshot(&self, read: LintQuery<'_>) -> rusqlite::Result<()> {
        self.db.snapshot(read)
    }
    fn commit(&self, batch: LintBatch) -> rusqlite::Result<()> {
        let hit = batch.needs().is_none_or(|n| n.reach(self.edited));
        if self.late.load(Ordering::Acquire) && hit {
            return Err(rusqlite::Error::InvalidQuery);
        }
        self.db.commit(batch)
    }
}

#[test]
fn a_late_call_is_kept_unless_one_of_its_inputs_was_written() {
    let file = r#"{"rules":{"no-debugger":"error"},"extends":["./base.json"]}"#;
    let import = r#"{"plugins":["import"],"extends":["./base.json"]}"#;
    let cases = [
        ("note.txt", file, true),
        // Not one of the 16 files of the call.
        ("f019.js", file, true),
        ("f003.js", file, false),
        (CONFIG, file, false),
        ("base.json", file, false),
        ("package.json", file, false),
        ("sub/.env", file, false),
        // What a rule of this plugin reads is not known.
        ("note.txt", import, false),
    ];
    for (edited, config, kept) in cases {
        let t = Tree::of(names(), TOOL, |ox| ox);
        let root = t.dir.path().join("repo");
        fs::write(root.join(CONFIG), config).unwrap();
        fs::write(root.join("base.json"), "{}").unwrap();
        let late = Arc::new(Late {
            db: t.db.clone(),
            late: AtomicBool::new(false),
            edited,
        });
        let mut options = OxlintOptions::new(
            &root,
            t.dir.path().join("wrapper"),
            std::env::vars_os().collect(),
            t.dir.path(),
        );
        options.env.remove(std::ffi::OsStr::new("VP_VERSION"));
        let options = OxlintProvider::new(options);
        let mut pass = LintPass::with_backend(
            LintPassOptions::new(&root, "w", LintTool::Oxlint, ObjectFormat::Sha1, 26),
            late.clone(),
            options,
        );
        let mut paths = names();
        paths.extend([CONFIG.into(), "base.json".into()]);
        let paths: Vec<_> = paths.iter().map(String::as_str).collect();
        let source = revision(&root, 1, &paths, CONFIG);
        // It has its permit and starts. From here on the revision is an old one.
        let report = pass.run_admitted(
            &source,
            &every(),
            || late.late.load(Ordering::Acquire),
            |_| {
                late.late.store(true, Ordering::Release);
                Ok::<_, LintGate>(())
            },
        );
        let passed = outcomes(&t.db, LintOutcome::Pass);
        let what = format!("{edited} beside {config}: {report:?}");
        if !kept {
            assert!(report.is_err() && passed.is_empty(), "{what}");
            continue;
        }
        assert!(report.unwrap().interrupted, "{what}");
        assert_eq!(passed, names()[..16], "{what}");
        late.late.store(false, Ordering::Release);
        let report = pass.run(&source, &every()).unwrap();
        assert_eq!((report.linted, report.failed), (4, None), "{what}");
    }
}
