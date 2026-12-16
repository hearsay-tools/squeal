use super::*;

pub(super) fn race(flag: &str, link: bool) {
    const FILE: &str = "sub/a.js";
    const NESTED: &str = "sub/.oxlintrc.json";
    let publication = flag == "--format";
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    let major = node_major();
    let policy = LintPolicy {
        include: vec![FILE.into()],
        ..policy()
    };
    let mut changed = None;
    for id in ["a", "b"] {
        let Some(dir) = fixture("oxlint") else { return };
        let root = dir.path();
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join(FILE), "debugger;").unwrap();
        fs::write(root.join(CONFIG_PATH), if publication { ON } else { OFF }).unwrap();
        fs::write(root.join("rules.json"), if publication { OFF } else { ON }).unwrap();
        assert_direct(root, FILE, publication);
        let edit = publication == (id == "a");
        let node = if edit {
            let command = if link {
                "ln -s ../rules.json"
            } else {
                "cp rules.json"
            };
            crate::lint::oxlint::script(
                root,
                &format!(
                    r#"
                if [ "$2" = {flag} ] && [ ! -e {NESTED} ]; then {command} {NESTED}; fi
                exec node "$@""#
                ),
            )
        } else {
            "node".into()
        };
        let mut pass = LintPass::new(
            LintPassOptions::new(root, id, LintTool::Oxlint, ObjectFormat::Sha1, major),
            db.clone(),
            OxlintProvider::new(OxlintOptions::new(
                root,
                node,
                std::env::vars_os().collect(),
                std::env::temp_dir(),
            )),
        );
        let rev = revision(root, 0, &[FILE, CONFIG_PATH, "rules.json"], FILE);
        let report = pass.run(&rev, &policy).unwrap();
        assert_direct(root, FILE, id == "b");
        let observed = (report.hits, report.linted, state(&db, id));
        if edit {
            assert_eq!(root.join(NESTED).is_symlink(), link);
            assert_eq!(observed, (0, 0, LintOutcome::Unknown), "{report:?}");
            assert_eq!(rows(&db), i64::from(!publication));
            changed = Some((id, pass, dir));
        } else if publication {
            assert_eq!(observed, (0, 1, LintOutcome::Fail));
            assert_debugger(&db, id);
        } else {
            assert_eq!(observed, (0, 1, LintOutcome::Pass));
            assert_eq!(rows(&db), 1);
        }
    }

    // Only after both roots ran: A's recovery must not warm B's cache.
    let (id, mut pass, dir) = changed.unwrap();
    let root = dir.path();
    if link {
        fs::remove_file(root.join(NESTED)).unwrap();
        fs::copy(root.join("rules.json"), root.join(NESTED)).unwrap();
    }
    let rev = revision(root, 1, &[FILE, CONFIG_PATH, "rules.json", NESTED], NESTED);
    let report = pass.run(&rev, &policy).unwrap();
    assert_eq!((report.hits, report.linted), (0, 1), "{report:?}");
    if publication {
        assert_eq!(state(&db, id), LintOutcome::Pass);
    } else {
        assert_eq!(state(&db, id), LintOutcome::Fail);
        assert_debugger(&db, id);
    }
}

fn assert_debugger(db: &SharedLintStore, id: &str) {
    let db = db.lock().unwrap();
    let state = db.states(id, Default::default()).unwrap().remove(0);
    let result = db
        .result(&state.check, &state.judged.unwrap().key)
        .unwrap()
        .unwrap();
    assert_eq!(result.findings[0].rule, Some("eslint(no-debugger)".into()));
}

#[test]
fn a_late_hit_after_admission_rechecks_even_above_the_nearest_config() {
    const FILE: &str = "sub/deep/a.js";
    const CONFIG: &str = "sub/deep/.oxlintrc.json";
    let Some(dir) = fixture("oxlint") else { return };
    let root = dir.path();
    fs::create_dir_all(root.join("sub/deep")).unwrap();
    fs::write(root.join(FILE), "debugger;").unwrap();
    fs::write(root.join(CONFIG), OFF).unwrap();
    let rev = revision(root, 0, &[FILE, CONFIG], FILE);
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    let major = node_major();
    let policy = LintPolicy {
        include: vec![FILE.into()],
        ..policy()
    };
    let run = |id| {
        LintPass::new(
            LintPassOptions::new(root, id, LintTool::Oxlint, ObjectFormat::Sha1, major),
            db.clone(),
            OxlintProvider::new(OxlintOptions::new(
                root,
                "node",
                std::env::vars_os().collect(),
                std::env::temp_dir(),
            )),
        )
    };
    let report = run("waiting")
        .run_admitted(
            &rev,
            &policy,
            || false,
            |_| {
                // After rekey missed, another producer writes the old answer while
                // this part waits. No second inputs() call or lint child is needed.
                assert_eq!(run("producer").run(&rev, &policy).unwrap().linted, 1);
                assert_eq!(state(&db, "producer"), LintOutcome::Pass);
                fs::write(root.join("sub/oxlint.config.mts"), "export default {};").unwrap();
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(
        (report.hits, report.linted, state(&db, "waiting")),
        (0, 0, LintOutcome::Unknown)
    );
    assert!(report.failed.unwrap().contains("sub/oxlint.config.mts"));
}
