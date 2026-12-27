//! 032-1054: `status` counts the functions that do not pass. A long-used store
//! holds 200,000 that do, so it reads none of those, as the stable release.

mod common;

use rusqlite::Connection;
use squeal_json::Value;
use squeal_sections::code::code_status;
use squeal_sections::inputs::CodePolicy;
use squeal_store::StoreKind;
use squeal_store::repos::ShellSession;

const MEASURES: [&str; 3] = ["complexity", "crap", "uncovered"];
const OUTCOMES: [&str; 4] = ["pass", "fail", "pending", "unknown"];
const SUMMARY: &str = r#"{"v":1,"since":1,"files":{"a.ts":{"state":"judged"}}}"#;

fn policy() -> CodePolicy {
    CodePolicy {
        complexity_enabled: true,
        threshold: Value::Int(20),
        coverage_enabled: true,
        crap_enabled: true,
        coverage_untested: true,
        crap_threshold: Value::Int(30),
        not_read: vec![],
        file_sets_crap: false,
        file_sets_untested: false,
    }
}

/// `n` functions of each worktree for the measure and outcome with number `n`.
fn rows(code: &Connection) {
    let mut id = 0;
    for wt in ["wt", "other"] {
        for (m, measure) in MEASURES.iter().enumerate() {
            for (o, outcome) in OUTCOMES.iter().enumerate() {
                for _ in 0..=(m * OUTCOMES.len() + o) {
                    id += 1;
                    let check = "INSERT INTO checks VALUES (?1,'a.ts','f'||?1,0)";
                    code.execute(check, [id]).unwrap();
                    let state = "INSERT INTO states(worktree_id,check_id,measure,outcome,value,
                        threshold,counted_at,blob,changed_at) VALUES (?1,?2,?3,?4,1,20,1,'b',1)";
                    code.execute(state, (wt, id, measure, outcome)).unwrap();
                }
            }
        }
    }
    let summary = "INSERT INTO meta(key,value) VALUES ('coverage:wt',?1)";
    code.execute(summary, [SUMMARY]).unwrap();
}

fn block(change: &str) -> Value {
    let dir = common::TempDir::new("code-states");
    let [main, code] =
        [StoreKind::Main, StoreKind::Code].map(|kind| dir.path().join(kind.file_name()));
    drop(common::empty(StoreKind::Main, &main));
    let db = common::empty(StoreKind::Code, &code);
    rows(&db);
    db.execute_batch(change).unwrap();
    db.close().unwrap();
    let shell = ShellSession {
        session: None,
        agent: None,
    };
    squeal_store::read(&main, StoreKind::Main, |s| {
        Ok(code_status(s, "wt", Some(&code), &policy(), &shell))
    })
    .map(Value::Object)
    .unwrap()
}

#[test]
fn every_measure_and_outcome_counts_with_and_without_the_index() {
    for change in ["", "DROP INDEX states_non_pass"] {
        let block = &block(change)["code"];
        assert_eq!(block["over"], 2, "{change}");
        assert_eq!(block["unknown"], 4, "{change}");
        assert_eq!(block["coverage"]["crap"], 6, "{change}");
        assert_eq!(block["coverage"]["uncovered"], 10, "{change}");
    }
}

/// No reader takes this row without an error, so a report proves that it was left.
#[test]
fn a_function_that_passes_is_not_read() {
    let foreign = "UPDATE states SET measure='foreign' WHERE outcome='pass'";
    assert_eq!(block(foreign)["code"]["over"], 2);
}
