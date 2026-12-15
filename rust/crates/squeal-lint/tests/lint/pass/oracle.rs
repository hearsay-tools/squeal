//! Run the actual TS pass in a separate scratch store on the same files, clock and revisions.
use super::super::eslint::repo;
use super::*;
use squeal_exec::{Call, Policy, collect};
use squeal_json::{Value, object, to_string};
use squeal_keys::lint::{FileInputs, lint_key, program_segment};
use std::{ffi::OsStr, time::Duration};
const ORACLE: &str = r#"
import {createLintPass} from './src/core/lint/pass/index.ts';
import {eslintProvider} from './src/core/lint/provider/eslint-provider.ts';
import {lintKey,environmentOf,programSegment} from './src/core/lint/pass/keys.ts';
import {lintStorePath} from './src/core/lint/store/open.ts';
import {DEFAULT_POLICY} from './src/core/types/policy.ts';
import {blobHash} from './src/core/hash/blob.ts';
import {writeFileSync,readFileSync,unlinkSync} from 'node:fs';
import {resolve} from 'node:path';
const {root,commonDir,config,texts,revised}=JSON.parse(process.argv[1]);
const script=resolve('plugins/claude-code/dist/cli/lint-worker.mjs');
const nodeMajor=Number(process.versions.node.split('.')[0]);
const provider=()=>eslintProvider({root,script});
const lint={...DEFAULT_POLICY.lint,enabled:true,include:['a.js']};
let revision=0;
const file=path=>({path,hash:blobHash(readFileSync(resolve(root,path)),'sha1')});
let listed=['a.js','eslint.config.mjs'];
let changed=['a.js'];
const files=()=>listed.map(file);
const source={latestRevision:()=>revision,changedPaths:()=>changed,file:p=>files().find(f=>f.path===p)??null,files,ignored:()=>[]};
const pass=createLintPass({root,commonDir,worktreeId:'w',format:'sha1',provider,source,
    policy:()=>({...DEFAULT_POLICY,lint}),installed:async()=> 'install',now:()=>revision*1000,
    log:console.error,onError:e=>{throw e}});
writeFileSync(resolve(root,'eslint.config.mjs'),config);
for (const text of texts) {
  writeFileSync(resolve(root,'a.js'),text);revision++;
  pass.nudge();await pass.idle();
}
const p=provider(); await p.open('sha1');
const snapshot=await p.refresh('none');
const inputs=(await p.inputs(['a.js'])).get('a.js');
await p.close();
const basis={snapshot,nodeMajor,installed:'install'};
const blob=path=>source.file(path)?.hash??null;
const segment=programSegment({listing:files(),
    program:['../🐈.ts','node_modules/pkg/index.js','🦀.js','\uE000.js'],
    extensions:new Set(),installed:'install',outside:()=>null});
const key=lintKey('a.js',{...inputs,wholeProgram:true},basis,blob,segment);
const environment=environmentOf(basis,lint,blob);
unlinkSync(resolve(root,'a.js'));
listed=['eslint.config.mjs']; revision++;
pass.nudge(); await pass.idle();
writeFileSync(resolve(root,'a.js'),'debugger;');
writeFileSync(resolve(root,'eslint.config.mjs'),revised);
listed=['a.js','eslint.config.mjs']; changed=listed; revision++;
pass.nudge(); await pass.idle();
await pass.close();
writeFileSync(resolve(root,'eslint.config.mjs'),config);
writeFileSync(resolve(root,'a.js'),texts.at(-1));
process.stdout.write(JSON.stringify({nodeMajor,segment,key,environment,db:lintStorePath(commonDir)}));
"#;
#[test]
fn live_keys_and_every_store_row() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let ts = tempfile::tempdir().unwrap();
    let rust = tempfile::tempdir().unwrap();
    let texts = [
        "1;",
        "debugger; // 🔥",
        "debugger;\nconst bad = 'α';",
        "1;",
        "debugger; // 🔥",
    ];
    let revised = "export default [{rules:{'no-debugger':'warn'}}];";
    let input = to_string(&object! {
        "root" => root.to_str().unwrap(),
        "commonDir" => ts.path().to_str().unwrap(),
        "config" => CONFIG,
        "revised" => revised,
        "texts" => texts.as_slice(),
    });
    let args = [
        "--import",
        "tsx",
        "--input-type=module",
        "-e",
        ORACLE,
        &input,
    ]
    .map(OsStr::new);
    let cwd = repo();
    let mut call = Call::new("node", &args);
    call.cwd = Some(&cwd);
    let limits = Policy::exec_file(Duration::from_secs(30));
    let output = collect(&call, &limits).unwrap();
    let ts = output
        .output(limits.node)
        .unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    let expected = squeal_json::parse(std::str::from_utf8(ts).unwrap()).unwrap();
    let node_major = expected["nodeMajor"].as_i64().unwrap();
    let mut provider = EslintProvider::new(options(root));
    provider.open(ObjectFormat::Sha1).unwrap();
    let snapshot = provider.refresh(LintRefresh::None).unwrap();
    let inputs = provider.inputs(&["a.js".into()]).unwrap();
    provider.close();
    let basis = key_basis(&snapshot, "install", node_major);
    let paths = ["a.js", "eslint.config.mjs"];
    let listing = revision(root, 5, &paths, "a.js").files;
    let blob = |p: &str| {
        listing
            .iter()
            .find(|(path, _)| path == p)
            .map(|(_, b)| b.clone())
    };
    let segment = program_segment(
        &listing,
        &[
            "../🐈.ts",
            "node_modules/pkg/index.js",
            "🦀.js",
            "\u{E000}.js",
        ],
        &[] as &[&str],
        "install",
        |_| None,
    );
    let key = lint_key(
        "a.js",
        FileInputs {
            config: &inputs["a.js"].config,
            whole_program: true,
        },
        &basis,
        blob,
        &segment,
    );
    assert_eq!(expected["key"], Value::from(key));
    assert_eq!(expected["segment"], Value::from(segment));
    assert_eq!(
        expected["environment"],
        Value::from(environment_of(&basis, &policy(), blob))
    );
    let shared = store(rust.path());
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, node_major),
        shared.clone(),
        provider,
    );
    for (i, text) in texts.iter().enumerate() {
        fs::write(root.join("a.js"), text).unwrap();
        pass.run(&revision(root, i as i64 + 1, &paths, "a.js"), &policy())
            .unwrap();
    }
    fs::remove_file(root.join("a.js")).unwrap();
    pass.run(&revision(root, 6, &paths[1..], "a.js"), &policy())
        .unwrap();
    fs::write(root.join("a.js"), "debugger;").unwrap();
    fs::write(root.join(paths[1]), revised).unwrap();
    let mut latest = revision(root, 7, &paths, paths[1]);
    latest.changes.push((7, "a.js".into()));
    let report = pass.run(&latest, &policy()).unwrap();
    assert_eq!(report.mode, PassMode::Config);
    assert_eq!(report.transitions, 0);
    pass.close();
    let path = shared.lock().unwrap().path().to_owned();
    let rows = dump(&path);
    let ts_rows = dump(Path::new(expected["db"].as_str().unwrap()));
    assert!(rows.iter().any(|s| s.contains("fail-changed")));
    assert_eq!(rows.len(), ts_rows.len());
    for (a, b) in rows.iter().zip(ts_rows) {
        assert_eq!(a, &b);
    }
}
