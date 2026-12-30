use super::eslint::{fixture, options};
use squeal_keys::files::{ObjectFormat, blob_hash};
use squeal_lint::{
    core::*,
    pass::*,
    provider::{eslint::*, oxlint::*, *},
    store::*,
    surface::*,
};
use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

fn store(dir: &Path) -> SharedLintStore {
    Arc::new(Mutex::new(LintStore::open_scratch(dir).unwrap()))
}
fn revision(root: &Path, n: i64, paths: &[&str], changed: &str) -> LintRevision {
    LintRevision {
        revision: n,
        now: n * 1000,
        installed: "install".into(),
        files: paths
            .iter()
            .map(|p| {
                (
                    p.to_string(),
                    blob_hash(&fs::read(root.join(p)).unwrap(), ObjectFormat::Sha1),
                )
            })
            .collect(),
        changes: vec![(n, changed.to_owned())],
        ..Default::default()
    }
}
const CONFIG: &str = "export default [{rules:{'no-debugger':'error','no-unused-vars':'warn'}}];";
fn policy() -> LintPolicy {
    LintPolicy {
        enabled: true,
        include: vec!["a.js".into()],
        ..Default::default()
    }
}
#[test]
fn edits_hit_cache_and_config_only_updates_the_summary() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let shared = store(scratch.path());
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        shared.clone(),
        EslintProvider::new(options(root)),
    );
    let config = "eslint.config.mjs";
    fs::write(root.join(config), CONFIG).unwrap();
    let consumer = Consumer {
        worktree_id: "w".into(),
        session_id: "s".into(),
        agent_id: "a".into(),
    };
    for (i, text) in [
        "1;",
        "debugger;",
        "debugger; const x = 1;",
        "1;",
        "debugger;",
    ]
    .iter()
    .enumerate()
    {
        fs::write(root.join("a.js"), text).unwrap();
        let rev = revision(root, i as i64 + 1, &[config, "a.js"], "a.js");
        let report = pass.run(&rev, &policy()).unwrap();
        assert_eq!(report.transitions, usize::from(i > 0));
        assert_eq!(report.hits, usize::from(i >= 3));
        assert_eq!(report.linted, usize::from(i < 3));
    }
    fs::remove_file(root.join("a.js")).unwrap();
    pass.run(&revision(root, 6, &[config], "a.js"), &policy())
        .unwrap();
    use LintChangeKind::*;
    let history = shared.lock().unwrap().after("w", 0).unwrap();
    assert_eq!(
        history
            .iter()
            .map(|r| r.transition.change.kind)
            .collect::<Vec<_>>(),
        [PassToFail, FailChanged, FailToPass, PassToFail, Removed]
    );
    register_lint(&shared.lock().unwrap(), &consumer, 6000).unwrap();
    fs::write(root.join("a.js"), "debugger;").unwrap();
    fs::write(
        root.join(config),
        "export default [{rules:{'no-debugger':'warn'}}];",
    )
    .unwrap();
    let report = pass
        .run(&revision(root, 7, &[config, "a.js"], config), &policy())
        .unwrap();
    assert_eq!(report.mode, PassMode::Config);
    let db = shared.lock().unwrap();
    assert_eq!(db.after("w", 0).unwrap(), history);
    let news = tell_lint(&db, &consumer, 7000, None).unwrap().unwrap();
    assert!(news.entries.is_empty());
    assert_eq!(
        news.summary.unwrap(),
        LintSummary {
            reason: SummaryReason::Config,
            revision: 7,
            failing: 1,
            stale: 0
        }
    );
}

#[test]
fn real_oxlint_uses_shared_cache_and_retires_only_its_tool() {
    let Some(dir) = fixture("oxlint") else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let shared = store(scratch.path());
    let ox = OxlintProvider::new(OxlintOptions::new(
        root,
        "node",
        std::env::vars_os().collect(),
        std::env::temp_dir(),
    ));
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Oxlint, ObjectFormat::Sha1, 26),
        shared.clone(),
        ox,
    );
    fs::write(
        root.join(".oxlintrc.json"),
        r#"{"rules":{"no-debugger":"error"}}"#,
    )
    .unwrap();
    fs::write(root.join("a.js"), "debugger;").unwrap();
    let rev = revision(root, 1, &["a.js", ".oxlintrc.json"], "a.js");
    let report = pass.run(&rev, &policy()).unwrap();
    assert_eq!(report.linted, 1, "{report:?}");
    let path = {
        let db = shared.lock().unwrap();
        assert!(
            db.meta(&format!("oxlint.cache:{}", root.display()))
                .unwrap()
                .unwrap()
                .contains("a.js")
        );
        assert!(db.meta("lint-cursor:w:oxlint").unwrap().is_some());
        db.set_meta("lint-cursor:w", "other tool").unwrap();
        let states = db.states("w", Default::default()).unwrap();
        assert_eq!(states[0].outcome, LintOutcome::Fail);
        assert_eq!(states[0].check.tool, LintTool::Oxlint);
        db.path().to_owned()
    };
    let rows = dump(&path);
    assert!(rows.iter().any(|s| s.contains("no-debugger")));
    pass.run(&rev, &LintPolicy::default()).unwrap();
    assert_eq!(dump(&path), rows);
    let mut lint = policy();
    lint.tools = vec![LintTool::Eslint];
    pass.run(&rev, &lint).unwrap();
    let db = shared.lock().unwrap();
    assert!(db.states("w", Default::default()).unwrap().is_empty());
    for key in ["cursor", "program", "inputs", "held", "timeouts"] {
        assert_eq!(db.meta(&format!("lint-{key}:w:oxlint")).unwrap(), None);
    }
    assert_eq!(db.last_id("w").unwrap(), 0);
    assert_eq!(
        db.meta("lint-cursor:w").unwrap().as_deref(),
        Some("other tool")
    );
}
fn dump(path: &Path) -> Vec<String> {
    squeal_store::read(
        path,
        squeal_store::StoreKind::Lint,
        squeal_store::dump::rows,
    )
    .unwrap()
}
mod oracle;
mod orchestration;

#[test]
fn unloadable_config_marks_prior_unknown_without_advancing_the_cursor() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let shared = store(scratch.path());
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        shared.clone(),
        EslintProvider::new(options(root)),
    );
    let config = "eslint.config.mjs";
    let paths = &[config, "a.js"];
    fs::write(root.join("a.js"), "debugger;").unwrap();
    fs::write(root.join(config), CONFIG).unwrap();
    let mut run = |n| {
        pass.run(&revision(root, n, paths, config), &policy())
            .unwrap()
    };
    assert_eq!(run(1).linted, 1);
    let meta = |name| shared.lock().unwrap().meta(name).unwrap();
    let before = meta("lint-cursor:w");
    fs::write(root.join(config), "throw new Error('bad config');").unwrap();
    let broken = run(2);
    assert!(broken.off.is_none());
    assert!(broken.failed.as_ref().unwrap().contains("does not load"));
    assert_eq!(meta("lint-failed:w"), broken.failed);
    assert_eq!(meta("lint-cursor:w"), before);
    let state = || {
        shared
            .lock()
            .unwrap()
            .states("w", Default::default())
            .unwrap()
            .remove(0)
    };
    assert_eq!(state().outcome, LintOutcome::Unknown);
    assert_eq!(state().judged.unwrap().outcome, JudgedOutcome::Fail);
    fs::write(root.join(config), CONFIG).unwrap();
    let recovered = run(3);
    assert_eq!(recovered.hits, 1);
    assert_eq!(state().outcome, LintOutcome::Fail);
    assert_eq!(meta("lint-failed:w"), None);
    assert_eq!(meta("lint-failures:w").as_deref(), Some("1"));
    assert_eq!(shared.lock().unwrap().last_id("w").unwrap(), 0);
}

#[test]
fn a_nudge_between_parts_leaves_backlog_for_the_next_revision() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let shared = store(scratch.path());
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        shared.clone(),
        EslintProvider::new(options(root)),
    );
    let lint = LintPolicy {
        include: vec!["*.js".into()],
        ..policy()
    };
    fs::write(root.join("eslint.config.mjs"), CONFIG).unwrap();
    let paths = (0..17).map(|i| format!("{i}.js")).collect::<Vec<_>>();
    for path in &paths {
        fs::write(root.join(path), "1;").unwrap();
    }
    let names = paths.iter().map(String::as_str).collect::<Vec<_>>();
    let mut rev = revision(root, 1, &names, "9.js");
    rev.refused = Some(LintGate {
        pending: false,
        busy: Some(19.),
        limit: 18.,
        cause: LintWaitCause::Ceiling,
    });
    let waiting = pass.run(&rev, &lint).unwrap();
    assert_eq!(waiting.wake_at, Some(3000));
    assert_eq!(waiting.linted, 0);
    rev.refused = None;
    let report = pass
        .run_until(&rev, &lint, || {
            let db = shared.try_lock().unwrap();
            assert!(db.connection().is_autocommit());
            assert!(db.meta("lint-cpu-wait:w").unwrap().is_none());
            true
        })
        .unwrap();
    assert!(report.interrupted);
    assert_eq!(report.linted, 16);
    fs::write(root.join("0.js"), "debugger;").unwrap();
    let next = revision(root, 2, &names, "0.js");
    let report = pass.run(&next, &lint).unwrap();
    assert_eq!(report.linted, 2);
    assert_eq!(report.transitions, 1);
}

mod admission;
pub(super) mod borrowed;
mod configs;
mod groups;
mod meanwhile;
mod refused;
mod sources;
mod starts;
