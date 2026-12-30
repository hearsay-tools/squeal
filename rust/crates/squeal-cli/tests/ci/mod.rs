//! Exercise the executable (including its private child) in disposable checkouts.
mod endpoint;
use squeal_ci::git_names::git;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::tempdir;

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn compare(root: &Path, args: &[&str], code: i32) -> Output {
    let run = |cmd: &mut Command| {
        cmd.env_clear()
            .env("PATH", env::var_os("PATH").unwrap())
            .env("HOME", root)
            .env("TMPDIR", env::temp_dir())
            .env("SQUEAL_TEST_NOW_MS", "1740000000000")
            .env("GITHUB_EVENT_NAME", "pull_request")
            .current_dir(root)
            .arg("ci")
            .args(args)
            .output()
            .unwrap()
    };
    let actual = run(&mut Command::new(env!("CARGO_BIN_EXE_squeal")));
    assert_eq!(actual.status.code(), Some(code), "{args:?}: {actual:?}");
    let repo = source();
    let mut node = Command::new("node");
    node.arg("--disable-warning=ExperimentalWarning");
    if repo.join("node_modules/tsx").exists() {
        node.arg("--import")
            .arg(repo.join("node_modules/tsx/dist/loader.mjs"))
            .arg(repo.join("src/cli/index.ts"));
    } else {
        node.arg(repo.join("plugins/claude-code/dist/cli/squeal.mjs"));
    }
    assert_eq!(actual, run(&mut node), "{args:?}");
    actual
}

#[test]
fn usage_and_private_child_guard() {
    let d = tempdir().unwrap();
    for args in [
        &[][..],
        &["bad"],
        &["endpoints-child"],
        &["record"],
        &["export"],
    ] {
        compare(d.path(), args, 2);
    }
}

#[test]
fn proof_select_and_pull_request_publish() {
    let d = tempdir().unwrap();
    let root = d.path();
    compare(root, &["select", "--shard", "2/3", "--shards", "3"], 0);
    git(root, &["init", "-q"]).unwrap();
    git(
        root,
        &[
            "-c",
            "user.email=a@b",
            "-c",
            "user.name=a",
            "commit",
            "--allow-empty",
            "-qm",
            "base",
        ],
    )
    .unwrap();
    compare(
        root,
        &["proof", "--against", "HEAD", "--json", "--exit-code"],
        0,
    );
    compare(root, &["publish", "unused.gz"], 1);
}

#[test]
fn record_preserves_stdio_environment_and_status() {
    let d = tempdir().unwrap();
    let out = compare(
        d.path(),
        &[
            "record",
            "--",
            "sh",
            "-c",
            "echo $SQUEAL_TEST_NOW_MS; exit 31",
        ],
        31,
    );
    assert_eq!(out.stdout, b"1740000000000\n");
    git(d.path(), &["init", "-q"]).unwrap();
    fs::write(
        d.path().join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"unit","include":["*.test.js"]}]}"#,
    )
    .unwrap();
    compare(d.path(), &["record", "--", "sh", "-c", "exit 0"], 0);
}

#[test]
fn withheld_shard_and_whole_recording() {
    let repo = source();
    if !repo.join("node_modules/tsx").exists() {
        return;
    }
    // The recipe registers a Vitest teardown. Outside Vitest own that cleanup here.
    let script = r#"
import {registerHooks} from 'node:module';
import {rmSync} from 'node:fs';
import {dirname} from 'node:path';
import {spawnSync} from 'node:child_process';
import {deepStrictEqual, equal} from 'node:assert/strict';
registerHooks({resolve(s,c,next){if(s==='vitest'&&c.parentURL.endsWith('cleanup.ts')) return {url:'data:text/javascript,export const afterEach=()=>{}',shortCircuit:true};return next(s,c)}});
const {CI_CASES}=await import('./test/contracts/cli/ci-cases.ts');
for(const c of CI_CASES.filter((c) => c.id.startsWith('ci-export-withheld'))){
  const made=c.recipe();
  const cwd=typeof made==='string'?made:made.cwd;
  equal(dirname(dirname(cwd)), process.cwd()+"/test/fixtures/vitest/.tmp");
  try {
    const run=(cmd,args)=>{
      const {status,stdout,stderr}=spawnSync(cmd,[...args,...c.argv],{cwd,encoding:'utf8',env:{...process.env,SQUEAL_TEST_NOW_MS:String(c.nowMs)}});
      rmSync(cwd+'/results.json.gz',{force:true});
      return {status,stdout,stderr};
    };
    const expected=run(process.execPath,['--disable-warning=ExperimentalWarning','--import',import.meta.resolve('tsx'),process.cwd()+'/src/cli/index.ts']);
    equal(expected.status,c.id.endsWith('all')?1:0);
    deepStrictEqual(run(process.argv[1],[]),expected,c.id);
  } finally { rmSync(dirname(cwd),{recursive:true}); }
}
"#;
    let output = Command::new("node")
        .current_dir(&repo)
        .args([
            "--import",
            "tsx",
            "--input-type=module",
            "-e",
            script,
            env!("CARGO_BIN_EXE_squeal"),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn recording_child_answers_over_the_private_pipe() {
    use squeal_ci::endpoints::{hash_in_child, here, object_format};
    use squeal_json::{array, object};
    let d = tempdir().unwrap();
    let root = d.path();
    git(root, &["init", "-q"]).unwrap();
    let request = object! {"paths"=>array![".git","absent"]};
    let exe = Path::new(env!("CARGO_BIN_EXE_squeal"));
    let reply = hash_in_child(exe, root, &request, None).unwrap();
    let kind = here(root, ".git", object_format(root).unwrap()).unwrap().0;
    assert_eq!(reply["hashes"], array![kind, squeal_json::Value::Null]);
}

#[test]
fn record_forwards_signals() {
    let tmp = tempdir().unwrap();
    let out = Command::new("python3")
        .current_dir(tmp.path())
        .args([
            "-c",
            include_str!("../../../squeal-ci/tests/ci/record/forward.py"),
            env!("CARGO_BIN_EXE_squeal"),
            "ci",
            "record",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn record_inherits_stdio_and_reports_spawn_and_signal_status() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("blocked"), "exit 0").unwrap();
    compare(root, &["record", "--", "./blocked"], 126);
    compare(root, &["record", "--", "./missing"], 127);
    git(root, &["init", "-q"]).unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"js","include":["*.test.mjs"]}]}"#,
    )
    .unwrap();
    let out = compare(
        root,
        &[
            "record",
            "--",
            "sh",
            "-c",
            "echo child; echo error >&2; kill -TERM $$",
        ],
        143,
    );
    assert_eq!(out.stdout, b"child\n");
    assert!(out.stderr.starts_with(b"error\n"));
}

#[test]
fn record_forwards_during_native_startup() {
    native_startup("forward");
}

#[test]
fn native_startup_fuse_exits_without_a_signal() {
    native_startup("no-signal");
}

fn native_startup(mode: &str) {
    let tmp = tempdir().unwrap();
    let out = Command::new("python3")
        .current_dir(tmp.path())
        .args([
            "-E",
            "-c",
            include_str!("startup.py"),
            env!("CARGO_BIN_EXE_squeal"),
            mode,
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}
