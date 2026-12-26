//! 032-767: another machine ran a test that makes a declared runtime file. The
//! file is there and not here. Its result counts, and the hooks must go on.
use super::settling::tree::*;
use super::*;
use std::os::unix::fs::PermissionsExt;

const B: &str = "b.test.mjs";
const ENTRY_B: &str = "  [app] b.test.mjs";
const D: &str = "d.test.mjs";
const ENTRY_D: &str = "  [app] d.test.mjs";
/// The other machine is a home folder beside the repository, with the real
/// runner: `LANE/there`.
const SSH: &str = r#"#!/bin/sh
set -e
PATH="$PATH:/bin:/usr/bin"
HOME="LANE/there"; export PATH HOME; mkdir -p "$HOME"; cd "$HOME"
for cmd; do :; done
exec sh -c "$cmd"
"#;
const MADE: &str = r#"{"runtimeFiles":[{"project":"app","tests":["d.test.mjs"],
    "paths":["made"],"createdByRun":true}],"#;

fn body(text: &str) -> String {
    format!(
        "import test from 'node:test';import fs from 'node:fs';test('works',()=>{{fs.writeFileSync('made','x');{text}}});"
    )
}
fn row(f: &Fixture, t: &Tree, path: &str) -> Value {
    let v = t.status(f);
    let rows = v["files"].as_array().unwrap();
    rows.iter().find(|r| r["path"] == path).unwrap().clone()
}
/// Asks again while the edit is being listed.
fn forced(f: &Fixture, t: &Tree) {
    wait(|| {
        let force = Request::Explicit {
            root: t.root.clone(),
            registration: t.id.clone(),
            action: crate::socket::Explicit::Force(vec![TestFileRef::new("app", D)]),
        };
        match f.service.dispatch(force, end()) {
            Err(Refusal::Busy) => false,
            reply => reply.is_ok() || panic!("{:?}", reply.err()),
        }
    });
}
/// Its key, as the store has it.
fn stored(f: &Fixture, t: &Tree) -> Option<String> {
    let id = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let sql = "SELECT key FROM test_file_keys WHERE worktree_id=? AND path=?";
        tx.query_row(sql, [id.as_str(), D], |r| r.get(0))
    })
    .unwrap()
}
/// `path` has run with this text there, and the hook says what changed.
#[track_caller]
fn ran(f: &Fixture, t: &Tree, path: &str, text: &str, failed: bool) {
    fs::write(t.root.join(path), body(text)).unwrap();
    if path == D {
        // An edit does not run it: its key is one that no local run can use.
        wait(|| row(f, t, D)["current"].as_bool() == Some(false));
        forced(f, t);
    }
    wait(|| {
        let r = row(f, t, path);
        let fails = r["known"]["fail"].as_i64().is_some_and(|n| n > 0);
        r["current"].as_bool() == Some(true) && fails == failed
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn news_is_told_beside_a_remote_result_whose_runtime_file_is_not_here() {
    let mut f = Fixture::new();
    let root = f.settings.root.clone();
    let home = root.parent().unwrap().join("lane");
    files(&root, &["app"]);
    lane(&mut f.settings, home.clone(), peer_config());
    let ssh = home.join("ssh");
    fs::write(&ssh, SSH.replace("LANE", home.to_str().unwrap())).unwrap();
    fs::set_permissions(ssh, fs::Permissions::from_mode(0o755)).unwrap();
    let config = root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replacen('{', MADE, 1)).unwrap();
    fs::write(root.join(D), body("")).unwrap();
    let id = f.register();
    let session = "s".into();
    let mut t = Tree {
        root,
        home,
        id,
        session,
    };
    t.introduce(&f);
    ran(&f, &t, B, "", false);
    t.silent(&f);
    assert_eq!(stored(&f, &t), None);
    forced(&f, &t);
    wait(|| row(&f, &t, D)["current"].as_bool() == Some(true));
    assert!(!t.root.join("made").exists());
    assert_eq!(row(&f, &t, D)["key"].as_str(), stored(&f, &t).as_deref());
    t.silent(&f);
    let broken = "throw Error('no')";
    ran(&f, &t, B, broken, true);
    told(t.batch(&f), FAILED, ENTRY_B);
    // A new key has no result of there yet.
    ran(&f, &t, D, broken, true);
    told(t.batch(&f), FAILED, ENTRY_D);
    t.silent(&f);
    f.service.unregister(&t.root, &t.id, end()).unwrap();
    t.id = f.register();
    wait(|| t.status(&f)["observation"]["ready"].as_bool() == Some(true));
    t.silent(&f);
    ran(&f, &t, B, "", false);
    told(t.batch(&f), FIXED, ENTRY_B);
    t.silent(&f);
}
