//! 032-874: with Vite's `preserveSymlinks`, no result is ever saved of a test
//! that imports through a linked folder, for nothing tells of an edit there.
//! A warm-up ends beside it, and nothing calls it passed.
use super::repo::Repo;
use squeal_json::Value;
use std::{fs, os::unix::fs::symlink, time::Instant};

const D: &str = "d.test.mjs";
const NAMED: &str = "No result of 1 test file can be saved";

fn repo() -> Repo {
    let r = Repo::new();
    // Without an import of Vitest, whose own folder can be a link too.
    r.only_vitest("globals:true", "resolve:{preserveSymlinks:true},");
    r.put("x.test.mjs", "test('plain',()=>{});");
    fs::create_dir(r.root.join("real")).unwrap();
    r.put("real/x.mjs", "export default 1;");
    symlink("real", r.root.join("sub")).unwrap();
    r.put(D, "import x from './sub/x.mjs'; test('linked',()=>{x});");
    r
}
#[track_caller]
fn ended(text: &str) {
    assert!(text.contains(NAMED), "{text}");
    for wrong in [
        "No verdict",
        "no verdict",
        "every test file",
        "run squeal warmup again",
    ] {
        assert!(!text.contains(wrong), "{wrong}: {text}");
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn a_warm_up_ends_beside_a_test_that_keeps_no_result() {
    let r = repo();
    let start = Instant::now();
    // Unknown is no pass, also when nothing more can be done about it.
    ended(&r.cli(&["warmup"], 3));
    ended(&r.cli(&["warmup"], 3));
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());

    let status = r.json(&["status", "--json"], 0);
    assert_eq!(status["fullSuite"]["atCurrentRevision"], Value::Bool(false));
    let all = r.cli(&["run", "--all", "--wait", "3000"], 3);
    assert!(!all.contains("every test file"), "{all}");
    let mut named = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let named = named
        .args(["status", "--wait", "3000", D])
        .output()
        .unwrap();
    assert_eq!(named.status.code(), Some(3), "{named:?}");

    // The set-up itself is complete, and to repeat it changes nothing.
    let mut setup = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let args = ["setup", "--yes", "--harness=claude-code", "--no-trust"];
    let setup = setup.args(args).output().unwrap();
    assert_eq!(setup.status.code(), Some(0), "{setup:?}");
    ended(&String::from_utf8(setup.stdout).unwrap());

    // A known failure of another file keeps its exit code.
    r.put("y.test.mjs", "test('broken',()=>{throw Error('ouch')});");
    let text = r.cli(&["warmup"], 1);
    ended(&text);
    assert!(text.contains("ouch"), "{text}");
}

/// 032-875. The run of such a test has an outcome, and it is told as that.
#[test]
#[ignore = "requires pnpm install"]
fn a_failure_of_a_test_that_keeps_no_result_is_told_and_never_kept() {
    let r = repo();
    let body = |ok| {
        format!(
            "import x from './sub/x.mjs'; test('linked',()=>{{if(!{ok})throw Error('ouch'+x)}});"
        )
    };
    let all = ["run", "--all", "--wait", "30000"];
    r.put(D, &body(false));
    for args in [&all[..], &all[..], &["run", "tests", D, "--wait", "30000"]] {
        let text = r.cli(args, 1);
        assert!(text.contains("ouch1"), "{args:?} {text}");
        assert!(text.contains("no result of it is saved"), "{args:?} {text}");
    }
    let named = ["status", "--wait", "30000", D];
    for args in [&named[..], &["status"]] {
        let text = r.cli(args, if args.len() > 1 { 3 } else { 0 });
        for part in [
            "FAIL  ",
            "linked",
            "ouch1",
            "at d.test.mjs:",
            "seen by a run at revision ",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("identifiable"), "{text}");
    }
    let text = r.cli(&named, 3);
    assert!(
        text.contains("failed, which is not a saved result"),
        "{text}"
    );
    // No key tells of an edit there, so this is never a known failure (032-1333).
    let text = r.cli(&["status"], 0);
    assert!(text.contains("Known failures: 0"), "{text}");
    // Another daemon knows of no result either.
    for restart in [false, true] {
        if restart {
            r.stop();
        }
        ended(&r.cli(&["warmup"], 3));
        let status = r.json(&["status", "--json"], 0);
        assert_eq!(status["fullSuite"]["atCurrentRevision"], Value::Bool(false));
        assert_eq!(status["testFileCounts"]["current"], 1, "{status:?}");
    }
    let results = "SELECT count(*) FROM results r JOIN checks c ON c.id=r.check_id WHERE c.test_path='d.test.mjs'";
    let kept = |sql| r.db().query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(kept(results), 0);

    r.put(D, &body(true));
    let text = r.cli(&all, 3);
    assert!(!text.contains("ouch"), "{text}");
    assert!(text.contains("no result of it is saved"), "{text}");
    let text = r.cli(&named, 3);
    assert!(
        text.contains("passed, which is not a saved result"),
        "{text}"
    );
    assert!(!text.contains("FAIL"), "{text}");
    assert_eq!(kept(results), 0);
}
