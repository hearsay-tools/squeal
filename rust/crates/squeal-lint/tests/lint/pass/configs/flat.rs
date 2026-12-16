//! The real flat-config bridge caches the result of a directory lookup too.
mod bounded;
mod typed;
use super::*;
use typed::{AfterRefresh, direct, project};

const ROOT: &str = "eslint.config.mjs";
const FILE: &str = "sub/deep/a.js";
const NESTED: &str = "sub/eslint.config.mjs";
const CONFIG_WITH_EDIT: &str = r#"
import {writeFileSync} from 'node:fs';
function edit(when) {
  if (process.env.EDIT === when) {
    writeFileSync('sub/eslint.config.mjs', `export default [{rules:{'no-debugger':'error'}}];`);
  }
}
const rule = {create() { return { DebuggerStatement() { edit('lint'); } }; }};
export default [{ignores: [path => {if (path.endsWith('a.js')) edit('inputs'); return false;}],
  plugins:{test:{rules:{edit:rule}}}, rules:{'test/edit':'error'}}];
"#;

#[test]
fn nested_flat_config_during_inputs_cannot_hit() {
    race("inputs");
}

#[test]
fn nested_flat_config_during_lint_cannot_publish() {
    race("lint");
}

fn race(when: &str) {
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    let policy = LintPolicy {
        include: vec![FILE.into()],
        ..policy()
    };
    for id in ["seed", "edit"] {
        if id == "seed" && when == "lint" {
            continue;
        }
        let Some(dir) = fixture("eslint") else { return };
        let root = dir.path();
        fs::create_dir_all(root.join("sub/deep")).unwrap();
        fs::write(root.join(FILE), "debugger;").unwrap();
        fs::write(root.join(ROOT), CONFIG_WITH_EDIT).unwrap();
        let mut opts = options(root);
        if id == "edit" {
            opts.env.insert("EDIT".into(), when.into());
        }
        let mut pass = LintPass::new(
            LintPassOptions::new(root, id, LintTool::Eslint, ObjectFormat::Sha1, node_major()),
            db.clone(),
            EslintProvider::new(opts),
        );
        let report = pass
            .run(&revision(root, 0, &[FILE, ROOT], FILE), &policy)
            .unwrap();
        if id == "seed" {
            assert_eq!(state(&db, id), LintOutcome::Pass, "{report:?}");
            continue;
        }
        assert!(root.join(NESTED).is_file(), "{report:?}");
        assert_eq!(
            (report.hits, state(&db, id)),
            (0, LintOutcome::Unknown),
            "{report:?}"
        );
        if when == "lint" {
            assert_empty(&db);
        }
        let report = pass
            .run(&revision(root, 1, &[FILE, ROOT, NESTED], NESTED), &policy)
            .unwrap();
        assert_eq!(state(&db, id), LintOutcome::Fail, "{report:?}");
    }
}

const PLAIN: &str = "export default [{rules:{'no-debugger':'off'}}];";
const TYPED: &str = "import 'typescript'; export default [{rules:{'no-debugger':'off'}}];";
const EARLY_EDIT: &str = r#"
import 'typescript';
import {copyFileSync} from 'node:fs';
export default [{ignores: [path => {
  if (process.env.EDIT === 'early' && path.endsWith('a.js')) {
    copyFileSync('rules.mjs', 'sub/eslint.config.mjs');
  }
  return false;
}], rules:{'no-debugger':'off'}}];
"#;
const FILES: [&str; 4] = [FILE, ROOT, "tsconfig.json", "rules.mjs"];

#[test]
fn refresh_lookup_cannot_hit() {
    refresh_race(TYPED, true);
}
#[test]
fn refresh_lookup_cannot_publish() {
    refresh_race(TYPED, false);
}
#[test]
fn refresh_lookup_in_ignores_cannot_hit() {
    refresh_race(EARLY_EDIT, true);
}
#[test]
fn refresh_lookup_without_typescript() {
    refresh_race(PLAIN, true);
}

fn refresh_race(config: &str, seeded: bool) {
    let Some(b) = project(config) else { return };
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    let policy = LintPolicy {
        include: vec![FILE.into()],
        ..policy()
    };
    let major = node_major();
    let opts = |root: &Path, id: &str| {
        LintPassOptions::new(root, id, LintTool::Eslint, ObjectFormat::Sha1, major)
    };
    if seeded {
        let a = project(config).unwrap();
        let root = a.path();
        let mut pass = LintPass::new(
            opts(root, "a"),
            db.clone(),
            EslintProvider::new(options(root)),
        );
        let r = pass.run(&revision(root, 0, &FILES, FILE), &policy).unwrap();
        assert_eq!(
            (r.hits, r.linted, state(&db, "a"), rows(&db)),
            (0, 1, LintOutcome::Pass, 1),
            "{r:?}"
        );
    }
    let root = b.path();
    direct(root, false);
    let mut worker = options(root);
    if config == EARLY_EDIT {
        worker.env.insert("EDIT".into(), "early".into());
        check_edit(
            LintPass::new(opts(root, "b"), db.clone(), EslintProvider::new(worker)),
            root,
            &db,
            &policy,
            config,
        );
    } else {
        let timed = AfterRefresh {
            real: EslintProvider::new(worker),
            edit: Some(root),
        };
        check_edit(
            LintPass::new(opts(root, "b"), db.clone(), timed),
            root,
            &db,
            &policy,
            config,
        );
    }
}

fn check_edit(
    mut pass: LintPass<impl LintProvider>,
    root: &Path,
    db: &SharedLintStore,
    policy: &LintPolicy,
    config: &str,
) {
    let before = rows(db);
    let r = pass.run(&revision(root, 0, &FILES, FILE), policy).unwrap();
    assert!(root.join(NESTED).is_file(), "{r:?}");
    direct(root, true);
    let observed = (r.hits, r.linted, state(db, "b"), rows(db));
    // Without TS the uncached worker can see the new config immediately.
    if config != PLAIN || observed != (0, 1, LintOutcome::Fail, before + 1) {
        assert_eq!(observed, (0, 0, LintOutcome::Unknown, before), "{r:?}");
        assert!(r.failed.as_deref().unwrap().contains(NESTED));
    }
    let mut files = FILES.to_vec();
    files.push(NESTED);
    let r = pass
        .run(&revision(root, 1, &files, NESTED), policy)
        .unwrap();
    assert_eq!(state(db, "b"), LintOutcome::Fail, "{r:?}");
    assert_eq!(rows(db), before + 1);
}

#[test]
fn inputs_cannot_adopt_an_unpinned_folder() {
    let Some(dir) = project(TYPED) else { return };
    let root = dir.path();
    let mut p = EslintProvider::new(options(root));
    p.open(ObjectFormat::Sha1).unwrap();
    p.refresh(LintRefresh::None).unwrap();
    fs::copy(root.join("rules.mjs"), root.join(NESTED)).unwrap();
    assert!(p.inputs(&[FILE.into()]).unwrap_err().contains("sub"));
}

#[test]
fn a_fresh_instance_pins_before_typed_lookup() {
    for level in [None, Some(LintRefresh::Instance), Some(LintRefresh::Thread)] {
        let Some(dir) = project(EARLY_EDIT) else {
            return;
        };
        let root = dir.path();
        let rev = revision(root, 0, &FILES, FILE);
        let mut opts = options(root);
        opts.env.insert("EDIT".into(), "early".into());
        let mut p = EslintProvider::new(opts);
        p.prepare_configs(&rev.files);
        let error = if let Some(level) = level {
            fs::rename(root.join("tsconfig.json"), root.join("hidden")).unwrap();
            p.open(ObjectFormat::Sha1).unwrap();
            assert!(!root.join(NESTED).exists());
            fs::rename(root.join("hidden"), root.join("tsconfig.json")).unwrap();
            p.prepare_configs(&rev.files);
            p.refresh(level).unwrap_err()
        } else {
            p.open(ObjectFormat::Sha1).unwrap_err()
        };
        assert!(
            root.join(NESTED).is_file() && error.off.contains(NESTED),
            "{error}"
        );
    }
}

#[test]
fn newly_listed_folder_refreshes_before_its_first_inputs() {
    let Some(dir) = project(TYPED) else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    let mut pass = LintPass::new(
        LintPassOptions::new(
            root,
            "b",
            LintTool::Eslint,
            ObjectFormat::Sha1,
            node_major(),
        ),
        db.clone(),
        EslintProvider::new(options(root)),
    );
    let policy = LintPolicy {
        include: vec![FILE.into()],
        ..policy()
    };
    // TS sees a.js before the ledger does. Its first lookup missed NESTED.
    let r = pass
        .run(&revision(root, 0, &FILES[1..], ROOT), &policy)
        .unwrap();
    assert!(r.failed.is_none() && r.off.is_none(), "{r:?}");
    fs::copy(root.join("rules.mjs"), root.join(NESTED)).unwrap();
    let r = pass.run(&revision(root, 1, &FILES, FILE), &policy).unwrap();
    assert_eq!((r.hits, state(&db, "b")), (0, LintOutcome::Fail), "{r:?}");
}

#[test]
fn unprovable_nested_config_stops_open_before_node() {
    let config =
        format!("import {{writeFileSync}} from 'node:fs'; writeFileSync('called',''); {TYPED}");
    let Some(dir) = project(&config) else { return };
    let root = dir.path();
    let mut p = EslintProvider::new(options(root));
    let mut rev = revision(root, 0, &FILES, FILE);
    p.prepare_configs(&rev.files);
    symlink("../rules.mjs", root.join(NESTED)).unwrap();
    assert!(p.open(ObjectFormat::Sha1).unwrap_err().off.contains(NESTED));
    fs::remove_file(root.join(NESTED)).unwrap();
    fs::create_dir(root.join(NESTED)).unwrap();
    assert!(p.open(ObjectFormat::Sha1).unwrap_err().off.contains(NESTED));
    fs::remove_dir(root.join(NESTED)).unwrap();
    rev.files.push(("../other.js".into(), String::new()));
    p.prepare_configs(&rev.files);
    assert!(p.open(ObjectFormat::Sha1).unwrap_err().off.contains("../"));
    assert!(!root.join("called").exists());
}
