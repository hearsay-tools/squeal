//! Compare a real invocation and its saved config to the existing TypeScript provider.
use super::*;
use squeal_json::{Value, array, object, to_string};
use squeal_lint::store::LintStore;
use std::sync::{Arc, Mutex};

#[test]
fn typescript_config_and_cache_match_real_provider() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    if !repo.join("node_modules/tsx").exists() {
        eprintln!("requires pnpm install");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(
        repo.join("node_modules/oxlint").canonicalize().unwrap(),
        root.join("node_modules/oxlint"),
    )
    .unwrap();
    fs::write(
        root.join("oxlint.config.ts"),
        r#"import { readFileSync } from 'node:fs';
        export default { rules: { 'no-debugger': readFileSync('a-severity.txt','utf8') } };"#,
    )
    .unwrap();
    fs::write(root.join("a-severity.txt"), "error").unwrap();
    let f = file("file.js", "/* 🐈 */ debugger;");
    fs::write(root.join(&f.path), &f.text).unwrap();
    let db = Arc::new(Mutex::new(LintStore::open_scratch(root).unwrap()));
    let mut ox = provider(root);
    ox.use_lint_store(db.clone());
    let decl = ox.open(ObjectFormat::Sha256).unwrap();
    let snap = ox.refresh(LintRefresh::None).unwrap();
    assert!(
        snap.environment.closure.contains(&"a-severity.txt".into()),
        "{snap:?}"
    );
    let inputs = ox.inputs(std::slice::from_ref(&f.path)).unwrap();
    let i = &inputs[&f.path];
    let report = ox.lint(std::slice::from_ref(&f)).unwrap();
    let LintFileResult::Findings(findings) = &report.results[&f.path] else {
        panic!("{report:?}")
    };
    assert_eq!(findings.len(), 1);
    let raw = db
        .lock()
        .unwrap()
        .meta(&format!("oxlint.cache:{}", root.display()))
        .unwrap()
        .unwrap();
    let expected = array![
        decl.config_files,
        snap.environment.closure,
        object! {"config"=>&i.config,"wholeProgram"=>i.whole_program},
        findings.iter().map(Value::from).collect::<Vec<_>>(),
        raw
    ];
    let out = std::process::Command::new("node")
        .current_dir(&repo)
        .args([
            "--import",
            "tsx",
            "--input-type=module",
            "-e",
            r#"
        import {oxlintProvider} from './src/core/lint/provider/oxlint/provider.ts';
        import {OxlintCache, memoryBacking} from './src/core/lint/provider/oxlint/cache.ts';
        const [root,text]=process.argv.slice(1);
        const backing=memoryBacking();
        const p=oxlintProvider({root,cache:new OxlintCache(backing)});
        try {
          const d=await p.open('sha256'); const s=await p.refresh('none');
          const path='file.js'; const inputs=await p.inputs([path]);
          const report=await p.lint([{path,text}]);
          process.stdout.write(JSON.stringify([d.configFiles,s.closure,inputs.get(path),
              report.results.get(path).findings, backing.get(`oxlint.cache:${root}`)]));
        } finally {await p.close();}
    "#,
        ])
        .arg(root)
        .arg(&f.text)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8(out.stdout).unwrap(), to_string(&expected));
    fs::write(root.join("a-severity.txt"), "off").unwrap();
    let refreshed = ox.refresh(LintRefresh::Instance).unwrap();
    assert_ne!(
        snap.environment.held["a-severity.txt"],
        refreshed.environment.held["a-severity.txt"]
    );
    assert!(
        matches!(&ox.lint(&[f]).unwrap().results["file.js"],LintFileResult::Findings(fs) if fs.is_empty())
    );
}

#[test]
fn a_previously_held_read_cannot_reload_through_a_link() {
    let Some(dir) = super::super::eslint::fixture("oxlint") else {
        return;
    };
    let root = dir.path();
    fs::write(
        root.join("oxlint.config.ts"),
        r#"import { readFileSync, appendFileSync } from 'node:fs';
        appendFileSync('called', 'x');
        export default { rules: { 'no-debugger': readFileSync('severity','utf8') } };"#,
    )
    .unwrap();
    fs::write(root.join("severity"), "error").unwrap();
    let mut ox = provider(root);
    ox.open(ObjectFormat::Sha1).unwrap();
    let initial = fs::read(root.join("called")).unwrap();
    fs::rename(root.join("severity"), root.join("real")).unwrap();
    std::os::unix::fs::symlink("real", root.join("severity")).unwrap();
    assert!(ox.refresh(LintRefresh::Instance).is_err());
    assert_eq!(fs::read(root.join("called")).unwrap(), initial);
}
