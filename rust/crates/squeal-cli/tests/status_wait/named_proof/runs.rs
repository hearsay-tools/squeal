//! Runs and daemons that start or end during a look.
use super::*;

const RETRY: [&str; 4] = ["retry", FILE, "--reason", "environment"];

/// A test that fails until `../fixed` is there, and then waits for `../release`.
const FLAKY: &str = "import test from 'node:test';import {n} from './m.mjs';
import {appendFileSync,existsSync} from 'node:fs';
test('t',async()=>{appendFileSync('../ran','x');if(!existsSync('../fixed'))throw Error('red with '+n);
while(!existsSync('../release'))await new Promise(r=>setTimeout(r,20));});\n";

#[test]
fn a_failure_whose_next_run_passes_is_no_failure() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let r = with(FLAKY);
        for name in ["fixed", "release"] {
            fs::write(r.home.join(name), "").unwrap();
        }
        let event = |r: &Repo| {
            r.run(&RETRY, 0);
            let sql = "SELECT count(*) FROM results r JOIN checks c ON r.check_id=c.id
                JOIN test_file_keys f ON r.key=f.key
                WHERE c.test_path=? AND c.kind='test' AND r.outcome='pass'";
            until("no pass", || {
                let n: i64 = db(r).query_row(sql, [FILE], |row| row.get(0)).unwrap();
                n > 0
            });
        };
        // That can take longer than the question may, so the rule from before ends it.
        let told = wait_and(&r, (20_000, &[FILE]), at, event, false);
        told.again();
        told.ends(0, "pass");
    }
}

#[test]
fn a_retry_that_runs_is_not_answered_with_the_old_result() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let r = with(FLAKY);
        fs::write(r.home.join("fixed"), "").unwrap();
        let told = wait(&r, (4000, &[FILE]), at, |r| {
            r.run(&RETRY, 0);
            until("it does not run", || {
                row(r, FILE).1.as_deref() == Some("running")
            });
        });
        fs::write(r.home.join("release"), "").unwrap();
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["result"], "none", "{}", told.why);
    }
}

/// The question names the registration that the look began with.
#[test]
fn a_daemon_that_restarts_is_not_asked_as_the_old_one() {
    let r = with(PASS);
    let told = wait(&r, (20_000, &[FILE]), Step::Asked, |r| {
        r.run(&["stop"], 0);
        r.run(&["start"], 0);
    });
    let own = told.own();
    assert!(!own[0].success(), "{}", told.why);
    match told.code {
        Some(0) => told.again(),
        code => assert_eq!(code, Some(3), "{}", told.why),
    }
}
