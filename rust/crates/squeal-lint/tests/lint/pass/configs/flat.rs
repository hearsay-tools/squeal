//! The real flat-config bridge caches the result of a directory lookup too.
use super::*;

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
