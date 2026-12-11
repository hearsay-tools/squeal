//! `test/contracts/policy-facts/facts.jsonl` (row 032-15): each case's root is rebuilt from its
//! recorded files, its policy read and its facts computed, and every fact `PolicyView` exposes,
//! printed as `facts.ts` prints them, must equal TypeScript's, byte for byte.

mod common;

use common::{contract, facts_json, root_of, test_file};
use squeal_states::PolicyFacts;
use squeal_states::model::TestFileRef;

#[test]
fn reproduces_every_golden_case() {
    let text = contract("policy-facts/facts.jsonl");
    let mut failures = Vec::new();
    let mut cases = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let case = squeal_json::parse(line).unwrap();
        let kind = case["kind"].as_str().unwrap_or("");
        assert_eq!(kind, "facts", "unknown kind {kind:?} in facts.jsonl");
        let name = case["name"].as_str().expect("a name");
        let input = &case["input"];
        let root = root_of(&input["files"]).expect("a case's root exists");
        let refs: Vec<TestFileRef> = input["refs"]
            .as_array()
            .expect("refs: a list")
            .iter()
            .map(test_file)
            .collect();
        let facts = PolicyFacts::read(&root.0).unwrap_or_else(|e| panic!("{name}: {e}"));
        let got = squeal_json::to_string(&facts_json(&facts, &refs));
        let want = squeal_json::to_string(&case["output"]);
        cases += 1;
        if got != want {
            failures.push(format!("{name}\n  want {want}\n  got  {got}"));
        }
    }
    assert!(cases > 0, "facts.jsonl holds no case");
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
