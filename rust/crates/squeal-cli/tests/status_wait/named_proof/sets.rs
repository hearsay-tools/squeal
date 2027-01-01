//! What selects more than one test file (032-1396).
use super::edits::{edit, fails, recorded};
use super::{holds::sql, *};

const SOURCE: &str = "m.mjs";
const READER: &str = "y.test.mjs";
const BELOW: &str = "sub/z.test.mjs";

/// Another test that reads `m.mjs`, and a folder with one that does not.
fn with_more(test: &str) -> Arc<Repo> {
    let reads = "import test from 'node:test';import './m.mjs';test('y',()=>{});\n";
    let below = test
        .replace("./m.mjs", "./n.mjs")
        .replace("../ran", "../ran2");
    let n = ("sub/n.mjs", "export const n=1;\n");
    let r = beside(&[(READER, reads), n, (BELOW, &below)], test);
    r.status(&["--wait=20000", READER], 0);
    r.status(&["--wait=20000", BELOW], (test != PASS).into());
    r
}

#[test]
fn a_source_and_a_folder_count_while_others_land() {
    let sets: [(&[&str], usize); 5] = [
        (&[SOURCE], 2),
        (&[SOURCE, FILE], 2),
        (&["sub"], 1),
        (&["sub", SOURCE], 3),
        (&["sub/n.mjs", READER], 2),
    ];
    for (test, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
        let r = with_more(test);
        for (paths, files) in sets {
            let told = wait(&r, (20_000, paths), Step::Asked, |_| ());
            assert_eq!(told.code, Some(code), "{paths:?} {}", told.why);
            assert_eq!(told.selection()["result"], result, "{}", told.why);
            let all = told.selection()["testFiles"].as_array().unwrap();
            assert_eq!(all.len(), files, "{}", told.why);
            assert_eq!(told.looks(), 1, "{}", told.why);
            assert_eq!(told.own().len(), 1, "{}", told.why);
        }
    }
}

/// That is a question about everything, so others that land are part of it.
#[test]
fn the_whole_worktree_waits_as_before() {
    let r = with(PASS);
    for paths in [&["."][..], &[".", FILE]] {
        let told = wait(&r, (2500, paths), Step::Asked, |_| ());
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["result"], "none", "{}", told.why);
        assert_eq!(told.own().len(), 0, "{}", told.why);
    }
}

/// From then on one of its tests may read the source (032-1416). The only test that is
/// listed still has its pass.
#[test]
fn a_runner_that_begins_to_fail_leaves_no_pass_for_a_source() {
    for at in STEPS {
        let told = wait_and(&with(PASS), (20_000, &[SOURCE]), at, no_vitest, false);
        told.again();
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["reason"], "runner-failed", "{}", told.why);
    }
}

/// A config that names Vitest, which is not installed.
fn no_vitest(r: &Repo) {
    edit("v.spec.mjs", "import './m.mjs';\n")(r);
    let config = "// vitest\nexport default {test:{include:['*.spec.mjs']}};\n";
    edit("vite.config.mjs", config)(r);
    let sql = "SELECT count(*) FROM meta WHERE key LIKE 'failed-runners.%'";
    until("no failed runner", || {
        0 < db(r)
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .unwrap()
    });
}

const JOINS: &str = "import test from 'node:test';import {n} from './m.mjs';
test('j',()=>{throw Error('joined with '+n)});\n";

#[test]
fn a_test_that_begins_to_read_the_source_is_part_of_its_verdict() {
    let other = "import test from 'node:test';test('j',()=>{});\n";
    let r = || beside(&[("j.test.mjs", other)], PASS);
    fails(r, &[SOURCE], "j.test.mjs", JOINS, |r| {
        recorded("j.test.mjs", JOINS, "j.test.mjs", r)
    });
}

#[test]
fn a_new_test_is_part_of_the_verdict_of_its_source_and_folder() {
    const BROKEN: &str = "import test from 'node:test';test('b',()=>{throw Error('new')});\n";
    let joined = |path: &'static str, text: &'static str| {
        move |r: &Repo| {
            edit(path, text)(r);
            let sql = "SELECT count(*) FROM test_file_keys WHERE path=?";
            until("not listed", || {
                let n: i64 = db(r).query_row(sql, [path], |row| row.get(0)).unwrap();
                n == 1
            });
        }
    };
    let j = "j.test.mjs";
    fails(|| with(PASS), &[SOURCE], j, JOINS, joined(j, JOINS));
    let k = "sub/k.test.mjs";
    fails(|| with_more(PASS), &["sub"], k, BROKEN, joined(k, BROKEN));
}

/// Each of the others alone is what the daemon and the store agree on.
#[test]
fn one_file_of_the_set_without_its_key_is_no_verdict() {
    let gone = sql("UPDATE test_file_keys SET key=key||'-gone' WHERE path='y.test.mjs'");
    let gone = Arc::new(gone);
    for at in STEPS {
        let gone = gone.clone();
        let told = wait(&with_more(PASS), (2500, &[SOURCE]), at, move |r| gone(r));
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["result"], "none", "{}", told.why);
    }
}
