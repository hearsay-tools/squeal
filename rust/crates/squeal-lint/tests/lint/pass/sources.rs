use super::*;
use std::{os::unix::fs::symlink, time::UNIX_EPOCH};

#[test]
fn a_link_never_supplies_lint_text_and_a_regular_replacement_is_linted() {
    for tool in [LintTool::Eslint, LintTool::Oxlint] {
        let Some(dir) = fixture(&tool.to_string()) else {
            return;
        };
        let root = dir.path().join("repo");
        fs::create_dir(&root).unwrap();
        fs::rename(dir.path().join("node_modules"), root.join("node_modules")).unwrap();
        fs::write(root.join("package.json"), "{}").unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let db = store(scratch.path());
        let config = match tool {
            LintTool::Eslint => ("eslint.config.mjs", CONFIG),
            LintTool::Oxlint => (".oxlintrc.json", r#"{"rules":{"no-debugger":"error"}}"#),
        };
        fs::write(root.join(config.0), config.1).unwrap();
        let opts = LintPassOptions::new(&root, "w", tool, ObjectFormat::Sha1, 26);
        match tool {
            LintTool::Eslint => check(opts, config.0, db, EslintProvider::new(options(&root))),
            LintTool::Oxlint => check(
                opts,
                config.0,
                db,
                OxlintProvider::new(OxlintOptions::new(
                    &root,
                    "node",
                    std::env::vars_os().collect(),
                    std::env::temp_dir(),
                )),
            ),
        }
    }
}

fn check(opts: LintPassOptions, config: &str, db: SharedLintStore, provider: impl LintProvider) {
    let root = opts.root.clone();
    let mut pass = LintPass::new(opts, db.clone(), provider);
    let file = root.join("subject.js");
    let target = root.with_file_name("shared.js");
    fs::write(&target, "debugger;").unwrap();
    fs::File::open(&target)
        .unwrap()
        .set_times(fs::FileTimes::new().set_accessed(UNIX_EPOCH))
        .unwrap();
    symlink("../shared.js", &file).unwrap();
    let lint = LintPolicy {
        include: vec!["subject.js".into()],
        ..policy()
    };
    let mut rev = revision(&root, 0, &[config], "subject.js");
    rev.files.push((
        "subject.js".into(),
        blob_hash(b"../shared.js", ObjectFormat::Sha1),
    ));
    let state = || {
        db.lock()
            .unwrap()
            .states("w", Default::default())
            .unwrap()
            .remove(0)
    };
    let report = pass.run(&rev, &lint).unwrap();
    assert_eq!(target.metadata().unwrap().accessed().unwrap(), UNIX_EPOCH);
    assert_eq!((report.linted, report.wake_at), (0, None));
    assert_eq!(state().outcome, LintOutcome::Unknown);
    fs::remove_file(&file).unwrap();
    fs::write(&file, "debugger;").unwrap();
    let rev = revision(&root, 1, &[config, "subject.js"], "subject.js");
    assert_eq!(pass.run(&rev, &lint).unwrap().linted, 1);
    assert_eq!(state().outcome, LintOutcome::Fail);

    // No provider lookup or cached failure for a link, even when its
    // recorded blob would hit the preceding regular file's key.
    fs::remove_file(&file).unwrap();
    symlink("debugger;", &file).unwrap();
    let mut linked = rev;
    linked.revision = 2;
    linked.changes = vec![(2, "subject.js".into())];
    let report = pass.run(&linked, &lint).unwrap();
    assert_eq!((report.hits, report.linted), (0, 0));
    assert_eq!(state().outcome, LintOutcome::Unknown);
}

#[test]
fn links_in_ancestors_fifos_and_directories_are_never_provider_inputs() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let config = "eslint.config.mjs";
    fs::write(root.join(config), CONFIG).unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("subject.js"), "debugger;").unwrap();
    symlink(outside.path(), root.join("linked")).unwrap();
    assert!(
        std::process::Command::new("mkfifo")
            .arg(root.join("pipe.js"))
            .status()
            .unwrap()
            .success()
    );
    fs::create_dir(root.join("dir.js")).unwrap();
    let mut rev = revision(root, 0, &[config], "linked/subject.js");
    let include: Vec<String> = ["linked/subject.js", "pipe.js", "dir.js"]
        .map(String::from)
        .into();
    for path in &include {
        rev.files
            .push((path.clone(), blob_hash(b"debugger;", ObjectFormat::Sha1)));
    }
    let db = store(outside.path());
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        db.clone(),
        EslintProvider::new(options(root)),
    );
    let report = pass
        .run(
            &rev,
            &LintPolicy {
                include,
                ..policy()
            },
        )
        .unwrap();
    assert_eq!((report.keyed, report.linted, report.wake_at), (0, 0, None));
    let states = db.lock().unwrap().states("w", Default::default()).unwrap();
    assert_eq!(states.len(), 3);
    assert!(states.iter().all(|s| s.outcome == LintOutcome::Unknown));
}
