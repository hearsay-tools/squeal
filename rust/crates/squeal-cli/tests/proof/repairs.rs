use super::Repo;
use std::{env, fs, os::unix::fs::PermissionsExt, path::Path};

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn source(manifest: &str, locks: &[&str]) -> Repo {
    let r = Repo::new();
    r.put("package.json", manifest);
    for lock in locks {
        r.put(lock, "{}");
    }
    r.put("x.test.cjs", "require('node:test')('value',()=>{let v;try{v=require('./generated.cjs')}catch{v=require('./x.cjs')} require('node:assert').equal(v,2)})");
    r.put("x.cjs", "module.exports=3");
    r.commit();
    r.put("x.cjs", "module.exports=2");
    r.commit();
    r
}
const PROOF: &[&str] = &[
    "proof",
    "x.test.cjs",
    "--case",
    "source",
    "--source",
    "x.cjs",
    "--base",
    "HEAD^",
    "--repeat",
    "2",
    "--json",
];
const PACKAGE: &str = r#"{"name":"fixture","version":"1.0.0"}"#;
fn command(r: &Repo, install: &str) -> std::process::Command {
    let bin = r.0.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    for name in ["npm", "pnpm", "yarn", "bun"] {
        script(&bin.join(name), install);
    }
    let mut c = r.command(env!("CARGO_BIN_EXE_squeal"));
    c.args(PROOF).env(
        "PATH",
        env::join_paths(
            std::iter::once(bin).chain(env::split_paths(&env::var_os("PATH").unwrap())),
        )
        .unwrap(),
    );
    c
}
fn report(c: &mut std::process::Command, code: i32) -> squeal_json::Value {
    let out = c.output().unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap()
}
#[test]
fn installs_both_mixed_trees_with_their_manager() {
    for (manifest, locks, expected) in [
        (PACKAGE, &["npm-shrinkwrap.json"][..], "npm ci"),
        (
            r#"{"packageManager":"npm@10"}"#,
            &["package-lock.json", "pnpm-lock.yaml"],
            "npm ci",
        ),
        (PACKAGE, &[], "npm install"),
        (PACKAGE, &["bun.lock"], "bun install --frozen-lockfile"),
        (PACKAGE, &["bun.lockb"], "bun install --frozen-lockfile"),
    ] {
        let r = source(manifest, locks);
        report(
            &mut command(&r, r#"echo "${0##*/} $*" >> "$HOME/commands""#),
            0,
        );
        assert_eq!(
            fs::read_to_string(r.0.path().join("home/commands")).unwrap(),
            format!("{expected}\n{expected}\n")
        );
    }
}
#[test]
fn delayed_host_counts_waiting_file_and_cleans_up() {
    let r = source(PACKAGE, &[]);
    let slow = r.0.path().join("node");
    script(&slow, "sleep 2\nexec node \"$@\"");
    let v = report(
        command(&r, ":").env("SQUEAL_NODE", slow).arg("--timeout=1"),
        3,
    );
    assert_eq!(v["notRun"], 1);
    assert!(v["rerun"].as_str().unwrap().contains("--timeout 60"));
    assert_eq!(v["runs"], 0);
    assert_eq!(fs::read_dir(r.0.path().join("tmp")).unwrap().count(), 0);
}
#[test]
fn install_setup_and_deadline_are_not_test_failures() {
    let r = source(PACKAGE, &[]);
    let index = fs::read(r.root().join(".git/index")).unwrap();
    for (install, reason) in [
        ("exit 7", "npm install: exit 7"),
        (
            "echo changed > x.cjs",
            "frozen install changed tracked inputs",
        ),
    ] {
        let v = report(&mut command(&r, install), 3);
        assert_eq!(v["files"][0]["reason"], reason);
        assert_eq!(v["runs"], 0);
        assert_eq!(v["notRun"], 0);
        assert!(v["rerun"].is_null());
    }
    let v = report(command(&r, "sleep 3").arg("--timeout=1"), 3);
    assert_eq!(v["notRun"], 1);
    assert_eq!(v["runs"], 0);
    assert_eq!(fs::read_dir(r.0.path().join("tmp")).unwrap().count(), 0);
    assert_eq!(fs::read(r.root().join(".git/index")).unwrap(), index);
    assert_eq!(
        fs::read_to_string(r.root().join("x.cjs")).unwrap(),
        "module.exports=2"
    );
    assert!(!r.root().join(".git/squeal").exists());
}
