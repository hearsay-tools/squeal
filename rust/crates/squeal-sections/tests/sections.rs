//! `sections.jsonl` (row 032-14): every case reproduced by the Rust sections.

mod common;

use common::Golden;
use squeal_json::Value;
use squeal_sections::daemon_notes::{daemon_notes, listing_failed};
use squeal_code::Collation;
use squeal_sections::inputs::{
    DaemonState, FileTally, HeaderFacts, NotableState, RuntimeFileRule, RuntimePolicy, StatesView,
};
use squeal_sections::keys::test_file_keys;
use squeal_sections::runtime::runtime_files;
use squeal_sections::unknown::{UnknownReads, unknown_test_files};
use squeal_sections::notes::notes;
use squeal_sections::remote::{containers_of, remote_of};
use squeal_store::{Snapshot, StoreError, StoreKind};

const KINDS: [&str; 8] = [
    "notes",
    "daemonNotes",
    "remote",
    "containers",
    "listingFailed",
    "runtimeFiles",
    "unknownTestFiles",
    "code",
];

#[test]
fn sections_golden() {
    let cases = common::golden("sections", &KINDS);
    assert!(!cases.is_empty());
    for case in &cases {
        let stores = common::stores(case);
        let worktree = case.text("worktreeId");
        let value = squeal_store::read(&stores.main, StoreKind::Main, |s| {
            section(case, s, &worktree)
        })
        .unwrap_or_else(|e| panic!("{}: {e}", case.id()));
        case.check(&value);
    }
}

fn section(case: &Golden, s: &Snapshot<'_>, worktree: &str) -> Result<Value, StoreError> {
    Ok(match case.kind.as_str() {
        "notes" => Value::Array(notes(s, worktree)?.into_iter().map(Value::from).collect()),
        "daemonNotes" => Value::Array(daemon_notes(s, worktree)?),
        "remote" => Value::Object(remote_of(s, worktree)?),
        "containers" => Value::Object(containers_of(s, worktree)?),
        "listingFailed" => {
            let header = case.input.get("header").expect("header");
            let facts = HeaderFacts {
                revision: match header.get("revision") {
                    Some(Value::Int(n)) => Some(*n as f64),
                    Some(Value::Real(x)) => Some(*x),
                    _ => None,
                },
                test_files_listed: header.get("testFilesListed").and_then(Value::as_bool),
            };
            let daemon = match case.text("daemon").as_str() {
                "alive" => DaemonState::Alive,
                _ => DaemonState::NotAlive,
            };
            Value::Object(listing_failed(&daemon_notes(s, worktree)?, &facts, daemon))
        }
        "runtimeFiles" => {
            let keys = test_file_keys(s, worktree)?;
            Value::Object(runtime_files(s, worktree, &keys, &runtime_policy(case))?)
        }
        "unknownTestFiles" => {
            let keys = test_file_keys(s, worktree)?;
            let states = states(case);
            let claimants = case.input.get("claimants").cloned().unwrap_or(Value::Null);
            let mut claimant = |row: &squeal_sections::keys::TestFileKey| {
                Ok(claimants.get(&row.id()).and_then(Value::as_str).map(str::to_owned))
            };
            let collation = Collation::from_env(|_| None);
            let reads = UnknownReads {
                states: &states,
                keys: &keys,
                lookup_only: case.input.get("lookupOnly").and_then(Value::as_bool).unwrap(),
                claimant: &mut claimant,
                collation: &collation,
            };
            Value::Object(unknown_test_files(s, worktree, reads)?)
        }
        other => panic!("{}: no reader for kind {other}", case.id()),
    })
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

fn runtime_policy(case: &Golden) -> RuntimePolicy {
    let policy = case.input.get("policy").expect("policy");
    let rules = policy
        .get("runtimeFiles")
        .and_then(Value::as_array)
        .expect("runtimeFiles")
        .iter()
        .map(|rule| RuntimeFileRule {
            project: rule.get("project").and_then(Value::as_str).unwrap().to_owned(),
            tests: strings(rule.get("tests")),
            paths: strings(rule.get("paths")),
            created_by_run: rule.get("createdByRun").and_then(Value::as_bool) == Some(true),
        })
        .collect();
    RuntimePolicy {
        rules,
        inputs: policy.get("inputs").cloned().expect("inputs"),
    }
}

fn states(case: &Golden) -> StatesView {
    let states = case.input.get("states").expect("states");
    let n = |v: &Value, key: &str| v.get(key).and_then(Value::as_i64).unwrap();
    let files = states
        .get("files")
        .and_then(Value::as_object)
        .unwrap()
        .iter()
        .map(|(id, t)| {
            let tally = FileTally {
                count: n(t, "count"),
                pending: n(t, "pending"),
                unknown: n(t, "unknown"),
            };
            (id.as_str().unwrap().to_owned(), tally)
        })
        .collect();
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap().to_owned();
    let notable = states
        .get("notable")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|st| NotableState {
            kind: text(st, "kind"),
            project: text(st, "project"),
            test_path: text(st, "testPath"),
            outcome: text(st, "outcome"),
            validity: text(st, "validity"),
            summary: st.get("summary").and_then(Value::as_js_str).cloned(),
        })
        .collect();
    StatesView { files, notable }
}
