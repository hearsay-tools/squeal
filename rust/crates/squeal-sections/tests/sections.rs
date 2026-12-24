//! `sections.jsonl` (row 032-14): every case reproduced by the Rust sections.

mod common;

use common::Golden;
use squeal_code::Collation;
use squeal_json::{JsString, Value};
use squeal_sections::code::code_status;
use squeal_sections::daemon_notes::{daemon_notes, listing_failed};
use squeal_sections::inputs::{
    CodePolicy, DaemonState, FileTally, HeaderFacts, NotableState, RuntimeFileRule, RuntimePolicy,
    StatesView,
};
use squeal_sections::keys::test_file_keys;
use squeal_sections::notes::notes;
use squeal_sections::remote::{containers_of, remote_of};
use squeal_sections::runtime::runtime_files;
use squeal_sections::unknown::{UnknownReads, unknown_test_files};
use squeal_store::repos::ShellSession;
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
            section(case, s, &worktree, &stores)
        })
        .unwrap_or_else(|e| panic!("{}: {e}", case.id()));
        match case.input.get("rustOutput") {
            // Where Rust differs by design (an older code store, spec 032 D8).
            Some(expected) => assert_eq!(
                squeal_json::to_string(&value),
                squeal_json::to_string(expected),
                "{}",
                case.id()
            ),
            None => case.check(&value),
        }
    }
}

fn section(
    case: &Golden,
    s: &Snapshot<'_>,
    worktree: &str,
    stores: &common::Stores,
) -> Result<Value, StoreError> {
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
                Ok(claimants
                    .get(&row.id())
                    .and_then(Value::as_str)
                    .map(str::to_owned))
            };
            let collation = Collation::from_env(|_| None);
            let reads = UnknownReads {
                states: &states,
                keys: &keys,
                lookup_only: case
                    .input
                    .get("lookupOnly")
                    .and_then(Value::as_bool)
                    .unwrap(),
                queue_known: true,
                claimant: &mut claimant,
                collation: &collation,
            };
            Value::Object(unknown_test_files(s, worktree, reads)?)
        }
        "code" => {
            let has_common_dir = case
                .input
                .get("hasCommonDir")
                .and_then(Value::as_bool)
                .unwrap();
            let store = has_common_dir.then_some(stores.code.as_path());
            Value::Object(code_status(
                s,
                worktree,
                store,
                &code_policy(case),
                &shell(case),
            ))
        }
        other => panic!("{}: no reader for kind {other}", case.id()),
    })
}

/// A policy's string list as JavaScript strings, lone surrogates kept; anything else where
/// TypeScript holds a string fails the case.
fn strings(value: Option<&Value>, what: &str) -> Vec<JsString> {
    value
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{what}: not an array"))
        .iter()
        .map(|item| js_string(item, what))
        .collect()
}

fn js_string(value: &Value, what: &str) -> JsString {
    value
        .as_js_str()
        .cloned()
        .unwrap_or_else(|| panic!("{what}: {value} is not a string"))
}

fn runtime_policy(case: &Golden) -> RuntimePolicy {
    let policy = case.input.get("policy").expect("policy");
    let rules = policy
        .get("runtimeFiles")
        .and_then(Value::as_array)
        .expect("runtimeFiles")
        .iter()
        .map(|rule| RuntimeFileRule {
            project: js_string(rule.get("project").expect("project"), "project"),
            tests: strings(rule.get("tests"), "tests"),
            paths: strings(rule.get("paths"), "paths"),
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

fn code_policy(case: &Golden) -> CodePolicy {
    let policy = case.input.get("policy").expect("policy");
    let flag = |key: &str| policy.get(key).and_then(Value::as_bool).expect(key);
    let value = |key: &str| policy.get(key).cloned().expect(key);
    CodePolicy {
        complexity_enabled: flag("complexityEnabled"),
        threshold: value("threshold"),
        coverage_enabled: flag("coverageEnabled"),
        crap_enabled: flag("crapEnabled"),
        coverage_untested: flag("coverageUntested"),
        crap_threshold: value("crapThreshold"),
        not_read: strings(policy.get("notRead"), "notRead"),
        file_sets_crap: flag("fileSetsCrap"),
        file_sets_untested: flag("fileSetsUntested"),
    }
}

/// The asking shell; `null` is a shell outside any agent session.
fn shell(case: &Golden) -> ShellSession {
    let shell = case.input.get("shell");
    let text = |key: &str| {
        shell
            .and_then(|v| v.get(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    ShellSession {
        session: text("session"),
        agent: text("agent"),
    }
}
