use super::select::kit::whole;
use squeal_ci::{
    codec::read_bundle,
    export::{run_at, run_cli},
};
use squeal_json::{parse, to_string};
use std::{fs, path::Path, process::Command};

#[test]
fn usage_before_checkout() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(run_cli(&[], dir.path()).0, 2);
}

// The recipes register afterEach with Vitest. Use the same recipes outside a
// Vitest suite by taking responsibility for their scratch directory ourselves.
#[test]
fn live_withheld_recipes() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    if !repo.join("node_modules/tsx").exists() {
        eprintln!("requires pnpm install");
        return;
    }
    for index in [0, 1] {
        let output=Command::new("node").current_dir(&repo).args(["--import","tsx","--input-type=module","-e",r#"
import {registerHooks} from 'node:module';
import {existsSync,readFileSync,unlinkSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
registerHooks({resolve(s,c,next){if(s==='vitest'&&c.parentURL.endsWith('cleanup.ts')) return {url:'data:text/javascript,export const afterEach=()=>{}',shortCircuit:true};return next(s,c)}});
const {CI_CASES}=await import('./test/contracts/cli/ci-cases.ts');
const {ciCommand}=await import('./src/cli/ci.ts');
const c=CI_CASES.filter(c=>c.id.startsWith('ci-export-withheld'))[Number(process.argv[1])],made=c.recipe(),cwd=typeof made==='string'?made:made.cwd;let stdout='',stderr='';
const status=await ciCommand(c.argv.slice(1),{cwd,now:()=>c.nowMs,stdout:s=>stdout+=s,stderr:s=>stderr+=s});
const path=cwd+'/results.json.gz';let bundle=null;
if(existsSync(path)){bundle=JSON.parse(gunzipSync(readFileSync(path)));unlinkSync(path)}
console.log(JSON.stringify({cwd,status,stdout,stderr,bundle,now:c.nowMs,argv:c.argv.slice(2)}));
"#,&index.to_string()]).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let row = parse(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .last()
                .unwrap(),
        )
        .unwrap();
        let cwd = Path::new(row["cwd"].as_str().unwrap());
        let scratch = cwd.parent().unwrap();
        assert_eq!(
            scratch.parent().unwrap(),
            repo.join("test/fixtures/vitest/.tmp")
        );
        let args = row["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        let (status, out, err) = run_at(&args, cwd, row["now"].as_i64().unwrap());
        let bundle = fs::read(cwd.join("results.json.gz"))
            .ok()
            .map(|bytes| read_bundle(&bytes).unwrap());
        fs::remove_dir_all(scratch).unwrap();
        assert_eq!(row["status"], index);
        assert_eq!(row["status"], i64::from(status), "{err}");
        assert_eq!(row["stdout"], out.as_str(), "{err}");
        assert_eq!(row["stderr"], err.as_str());
        let mut expected = row["bundle"].clone();
        if !expected.is_null() {
            whole(&mut expected);
        }
        assert_eq!(to_string(&expected), to_string(&bundle.into()));
    }
}

#[test]
fn no_part_carry_still_requires_a_commit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    squeal_ci::git_names::git(root, &["init", "-q"]).unwrap();
    fs::write(root.join("plan"), r#"{"format":"squeal-select/1","to":{"commit":null},"exports":[],"full":false,"reasons":[],"projects":[],"shards":[]}"#).unwrap();
    let argv = ["--carry=earlier.gz", "--select=plan"].map(str::to_owned);
    let (code, out, err) = run_cli(&argv, root);
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert_eq!(
        err,
        "squeal ci export: cannot read HEAD's tree: HEAD names no commit; wrote nothing\n"
    );
}
