//! Spec 032 D4: every line of `test/contracts/keys/vectors.jsonl` reproduced.
//!
//! Each vector is dispatched by `kind`. A kind with no reader fails, unless it
//! is pending in [`PENDING`] with the row that ports it; a pending kind whose
//! every vector now matches fails too (spec 016's UNEXPECTED PASS), so the
//! list cannot go stale. Outputs compare as `JSON.stringify` text.

mod core;
mod corpus;
mod failure;
mod input;
mod lint;
mod packages;
mod tree;

use squeal_json::Value;
use std::collections::BTreeMap;

const VECTORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../test/contracts/keys/vectors.jsonl"
);

/// Kinds another row ports, with that row.
const PENDING: &[(&str, &str)] = &[];

/// What a reader gives: the output, or no reader for the kind.
pub type Outcome = Option<Value>;

fn reproduce(kind: &str, input: &Value) -> Outcome {
    core::reproduce(kind, input)
        .or_else(|| (kind == "corpusKey").then(|| corpus::reproduce(input)))
        .or_else(|| lint::reproduce(kind, input))
        .or_else(|| failure::reproduce(kind, input))
}

#[derive(Default)]
struct Tally {
    matched: usize,
    corpus: usize,
    pending: BTreeMap<String, (usize, usize)>,
    failures: Vec<String>,
}

fn check(lines: &str, pending: &[(&str, &str)]) -> Tally {
    let mut tally = Tally::default();
    for (number, line) in lines.lines().enumerate().skip(1) {
        let vector: Value = squeal_json::parse(line).expect("a vector is JSON");
        let kind = vector["kind"].as_str().expect("a vector has a kind");
        let at = format!(
            "line {} {kind} {:?}",
            number + 1,
            vector["name"].as_str().unwrap_or("")
        );
        let expected = squeal_json::to_string(&vector["output"]);
        let actual = reproduce(kind, &vector["input"]).map(|v| squeal_json::to_string(&v));
        let same = actual.as_deref() == Some(expected.as_str());
        if pending.iter().any(|(k, _)| *k == kind) {
            let entry = tally.pending.entry(kind.to_owned()).or_default();
            entry.0 += 1;
            entry.1 += usize::from(same);
            continue;
        }
        match actual {
            None => tally
                .failures
                .push(format!("{at}: no reader for this kind")),
            Some(_) if same => {
                tally.matched += 1;
                tally.corpus += usize::from(kind == "corpusKey");
            }
            Some(actual) => {
                tally
                    .failures
                    .push(format!("{at}:\n  expected {expected}\n  actual   {actual}"));
            }
        }
    }
    for (kind, (count, passing)) in &tally.pending {
        if passing == count {
            let row = pending
                .iter()
                .find(|(k, _)| k == kind)
                .map_or("", |(_, r)| r);
            tally.failures.push(format!(
                "UNEXPECTED PASS: pending kind {kind} ({row}) matches all {count} vectors; remove it from PENDING"
            ));
        }
    }
    tally
}

#[test]
fn reproduces_every_vector() {
    let text = std::fs::read_to_string(VECTORS).expect("vectors.jsonl is readable");
    let tally = check(&text, PENDING);
    assert!(
        tally.failures.is_empty(),
        "{} vectors differ:\n{}",
        tally.failures.len(),
        tally.failures.join("\n")
    );
    let pending: usize = tally.pending.values().map(|(count, _)| count).sum();
    println!(
        "{} vectors reproduced ({} corpusKey), {pending} pending ({:?})",
        tally.matched, tally.corpus, tally.pending
    );
    assert!(tally.pending.is_empty());
    assert!(tally.corpus >= 16);
}

#[test]
fn header_names_this_port_s_encodings() {
    let text = std::fs::read_to_string(VECTORS).expect("vectors.jsonl is readable");
    let header: Value = squeal_json::parse(text.lines().next().unwrap_or("")).expect("a header");
    assert_eq!(header["contract"], "squeal-keys");
    assert_eq!(
        header["keyFormat"],
        squeal_keys::environment::KEY_FORMAT_VERSION
    );
    let tags = &header["encodings"];
    let ours = [
        (
            "keys/environment-hash#ENVIRONMENT_ENCODING",
            squeal_keys::environment::ENVIRONMENT_ENCODING,
        ),
        (
            "keys/check-key#KEY_ENCODING",
            squeal_keys::check_key::KEY_ENCODING,
        ),
        (
            "keys/check-key#LISTED_ON_DISK",
            squeal_keys::check_key::LISTED_ON_DISK,
        ),
        ("lint/pass/keys#LINT_KEY", squeal_keys::lint::LINT_KEY),
        (
            "scheduler/walk-view#VIEW_ENCODING",
            squeal_keys::walk::VIEW_ENCODING,
        ),
    ];
    for (name, value) in ours {
        assert_eq!(tags[name], value, "{name}");
    }
}

#[test]
fn a_changed_output_fails() {
    let text = std::fs::read_to_string(VECTORS).expect("vectors.jsonl is readable");
    // One character of the first environment hash, 0 to 1 or anything else to 0.
    let at = text.find("\"output\":\"").expect("a string output") + 10;
    let mut changed = text.clone();
    let flipped = if &text[at..=at] == "0" { "1" } else { "0" };
    changed.replace_range(at..=at, flipped);
    let tally = check(&changed, PENDING);
    assert_eq!(tally.failures.len(), 1, "{:?}", tally.failures);
}

#[test]
fn a_pending_kind_that_passes_fails() {
    let text = std::fs::read_to_string(VECTORS).expect("vectors.jsonl is readable");
    let header = text.lines().next().unwrap_or("");
    let line = text
        .lines()
        .find(|l| l.contains(r#""kind":"compare""#))
        .expect("a compare vector");
    let tally = check(&format!("{header}\n{line}\n"), &[("compare", "a test row")]);
    assert_eq!(tally.pending["compare"], (1, 1));
    assert_eq!(tally.failures.len(), 1);
    assert!(tally.failures[0].starts_with("UNEXPECTED PASS: pending kind compare (a test row)"));
}
