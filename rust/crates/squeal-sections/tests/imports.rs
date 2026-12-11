//! `test/contracts/status-sections/imports.jsonl` reproduced: the imports fields of the snapshot
//! and `squealMismatchOf` (row 032-14).

mod common;

use squeal_json::Value;
use squeal_sections::imports::{blocking_differences_of, imports_of, squeal_mismatch_of};
use squeal_sections::keys::test_file_keys;
use squeal_store::StoreKind;

#[test]
fn imports_golden() {
    let cases = common::golden(
        "imports",
        &["importsOf", "squealMismatch", "blockingDifferences"],
    );
    assert!(!cases.is_empty());
    for case in &cases {
        if case.kind == "blockingDifferences" {
            // Descriptors alone, no store.
            let text = |key: &str| match &case.input[key] {
                Value::Null => None,
                value => Some(value.as_str().expect("descriptor text").to_owned()),
            };
            let (exported, local) = (text("exported"), text("local"));
            let texts = blocking_differences_of(exported.as_deref(), local.as_deref());
            case.check(&Value::Array(texts.into_iter().map(Value::from).collect()));
            continue;
        }
        let stores = common::stores(case);
        let worktree = case.text("worktreeId");
        let actual = squeal_store::read(&stores.main, StoreKind::Main, |s| {
            Ok(match case.kind.as_str() {
                "importsOf" => {
                    let shared_ref_set = !case.input["sharedRef"].is_null();
                    let keys = test_file_keys(s, &worktree)?;
                    let read = imports_of(s, &worktree, &keys, shared_ref_set)?;
                    squeal_json::object! {
                        "fragment" => Value::Object(read.fragment),
                        "imports" => Value::Array(read.imports),
                    }
                }
                "squealMismatch" => Value::Object(squeal_mismatch_of(s, &worktree)?),
                other => panic!("{}: unknown kind {other}", case.id()),
            })
        })
        .unwrap_or_else(|e| panic!("{}: {e}", case.id()));
        case.check(&actual);
    }
}
