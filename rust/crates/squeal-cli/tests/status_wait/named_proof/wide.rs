//! What counts for more than the named files: a setup of their project that failed
//! (032-1395).
use super::{edits::READER, holds::sql, *};

/// As after a run of another file of this project.
const FAILED: &str = "INSERT INTO checks (kind,project,test_path,full_name,templated,first_seen_at)
      SELECT 'setup',project,'setup.mjs','globalSetup',0,1 FROM checks WHERE full_name='t';
    INSERT INTO known_states (worktree_id,check_id,outcome,validity,observed_at,summary)
      SELECT s.worktree_id,n.id,'fail','current',1,'down' FROM known_states s
      JOIN checks t ON t.id=s.check_id AND t.full_name='t' JOIN checks n ON n.kind='setup'";
const ENDED: &str = "UPDATE known_states SET outcome='pass',summary=NULL
    WHERE check_id IN (SELECT id FROM checks WHERE kind='setup')";

fn ends(told: &Told, setups: Option<i64>) {
    let why = &told.why;
    assert_eq!(told.code, Some(setups.is_some().into()), "{why}");
    assert_eq!(told.selection()["outcome"], "settled", "{why}");
    let failures = &told.selection()["verdict"]["failures"];
    assert_eq!(failures["setups"].as_i64(), setups, "{why}");
}

#[test]
fn a_setup_that_fails_meanwhile_is_no_pass() {
    for at in STEPS {
        let told = wait(&with(PASS), (20_000, &[FILE]), at, sql(FAILED));
        told.again();
        answered(&told, at);
        ends(&told, Some(1));
    }
}

#[test]
fn a_setup_that_works_again_is_no_failure() {
    for at in STEPS {
        let r = with(PASS);
        sql(FAILED)(&r);
        let told = wait(&r, (20_000, &[FILE]), at, sql(ENDED));
        told.again();
        answered(&told, at);
        ends(&told, None);
    }
}

/// What follows the answer is caught by the last read, as the command has that answer.
fn answered(told: &Told, at: Step) {
    if at == Step::Told {
        assert!(told.own()[0].success(), "{}", told.why);
    }
}

/// It counts as well when it is no news in this look.
#[test]
fn a_setup_that_has_failed_is_told_while_others_land() {
    let r = with(PASS);
    sql(FAILED)(&r);
    let told = wait(&r, (20_000, &[FILE]), Step::Asked, |_| ());
    ends(&told, Some(1));
    assert_eq!(told.looks(), 1, "{}", told.why);
}

#[test]
fn a_setup_of_another_project_says_nothing_of_this_one() {
    let other = format!("{FAILED};UPDATE checks SET project='other' WHERE kind='setup'");
    let other = sql(Box::leak(other.into_boxed_str()));
    let told = wait(&with(PASS), (20_000, &[FILE]), Step::Asked, other);
    ends(&told, None);
    assert_eq!(told.looks(), 1, "{}", told.why);
}

/// The same with Vitest and a run of another file, between the status and the proof.
#[test]
#[ignore = "requires pnpm install"]
fn a_global_setup_that_fails_for_another_file_is_no_pass() {
    let r = Repo::new();
    let put = |path: &str, text: &str| fs::write(r.root.join(path), text).unwrap();
    put(".gitignore", "node_modules/\n");
    let vitest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
    std::os::unix::fs::symlink(vitest, r.root.join("node_modules/vitest")).unwrap();
    put("package.json", r#"{"type":"module"}"#);
    put(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false},
            "checks":[{"name":"suite","runner":"vitest","at":"manual","tests":["y.test.mjs"]}]}"#,
    );
    put(
        "vitest.config.mjs",
        "export default {test:{cache:false,globalSetup:['./setup.mjs'],include:['*.test.mjs']}};",
    );
    put(
        "setup.mjs",
        "import fs from 'node:fs';
export default function(){if(fs.existsSync('../down'))throw Error('missing service')}",
    );
    for file in [FILE, READER] {
        put(file, "import {it} from 'vitest';it('good',()=>{});");
    }
    r.run(&["start"], 0);
    r.status(&["--wait=20000", FILE], 0);
    // A daemon that starts anew takes the pass from the store.
    r.run(&["stop"], 0);
    r.run(&["start"], 0);
    // Just after a start this can ask for a run, as the store does not tell the pass yet.
    r.status(&["--wait=20000", FILE], 0);
    put("../down", "");
    let r = Arc::new(r);
    let failed = |r: &Repo| {
        let run = ["run", "suite", READER];
        r.cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(run)
            .output()
            .unwrap();
        let sql = "SELECT count(*) FROM known_states s JOIN checks c ON s.check_id=c.id
            WHERE c.kind='setup' AND s.validity='current' AND s.outcome='fail'";
        until("the setup has not failed", || {
            1 == db(r)
                .query_row(sql, [], |row| row.get::<_, i64>(0))
                .unwrap()
        });
    };
    let told = wait(&r, (20_000, &[FILE]), Step::Proof, failed);
    told.again();
    ends(&told, Some(1));
}
