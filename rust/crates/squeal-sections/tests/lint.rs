//! `test/contracts/status-sections/lint.jsonl`: the `lint` block of every case, as TypeScript's
//! `lintStatusOf` gives it, or as `rustOutput` gives it where spec 032 D8 keeps Rust apart.

mod common;

use std::time::{SystemTime, UNIX_EPOCH};

use squeal_code::Collation;
use squeal_json::Value;
use squeal_sections::lint::{LintInputs, lint_status_of};
use squeal_store::StoreKind;
use squeal_store::repos::ShellSession;

#[test]
fn lint_golden() {
    let cases = common::golden("lint", &["lintStatus"]);
    assert!(!cases.is_empty());
    // TypeScript's generator sorts with the root collation (`C.UTF-8`, or no locale set).
    let collation = Collation::from_env(|_| None);
    // TypeScript judges a wait for CPU fresh by `Date.now()`; the cases' records are fresh, or
    // stale, at any moment of this century.
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64;
    for case in &cases {
        let stores = common::stores(case);
        let shell = case.input.get("shell").expect("input.shell");
        let text = |v: &Value| v.as_str().map(str::to_owned);
        let shell = ShellSession {
            session: shell.get("session").and_then(text),
            agent: shell.get("agent").and_then(text),
        };
        let worktree_id = case.text("worktreeId");
        let inputs = LintInputs {
            enabled: case
                .input
                .get("lintEnabled")
                .and_then(Value::as_bool)
                .unwrap(),
            store: &stores.lint,
            worktree_id: &worktree_id,
            shell: &shell,
            collation: &collation,
            now_ms,
        };
        let block = squeal_store::read(&stores.main, StoreKind::Main, |main| {
            lint_status_of(main, &inputs)
        })
        .unwrap_or_else(|e| panic!("{}: {e}", case.id()));
        let actual = Value::Object(block);
        match case.input.get("rustOutput") {
            Some(want) => assert_eq!(
                squeal_json::to_string(&actual),
                squeal_json::to_string(want),
                "{}: Rust differs from its own expected output (spec 032 D8)",
                case.id()
            ),
            None => case.check(&actual),
        }
    }
}
