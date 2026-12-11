//! `sections.jsonl` (row 032-14): every case reproduced by the Rust sections.

mod common;

use common::Golden;
use squeal_json::Value;
use squeal_sections::daemon_notes::{daemon_notes, listing_failed};
use squeal_sections::inputs::{DaemonState, HeaderFacts};
use squeal_sections::notes::notes;
use squeal_sections::remote::{containers_of, remote_of};
use squeal_store::{Snapshot, StoreError, StoreKind};

const KINDS: [&str; 5] = [
    "notes",
    "daemonNotes",
    "remote",
    "containers",
    "listingFailed",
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
        other => panic!("{}: no reader for kind {other}", case.id()),
    })
}
