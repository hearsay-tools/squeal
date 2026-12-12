//! Row 032-21: every line of `test/contracts/status-detail/detail.jsonl` reproduced.
//!
//! Each line names a TypeScript function (`kind`), its input and its output, or what it threw.
//! The input decodes into the crate's views as a snapshot value would, with the decoders' own
//! strictness: a missing argument or one of the wrong type fails the case with its path. The
//! port's output, written as `JSON.stringify` text, must equal the line's byte for byte. A case
//! with `collation` answers `localeCompare` from the signs Node gave; any other pair, or a
//! comparison in a case without them, fails. A kind with no port fails.

use std::cmp::Ordering;

use squeal_json::{JsString, Object, Value};
use squeal_text::check::CheckId;
use squeal_text::daemon::InvalidTime;
use squeal_text::decode::{Decoded, boolean, list, number, text};
use squeal_text::detail::block::{DetailView, detail_lines, hidden_parts};
use squeal_text::detail::checks::{
    KnownFailureCounts, NotCurrentHeader, Validity, counted_text, earlier_failures_lines,
    failure_count_text, known_failure_counts, not_current_text, parts_suffix, split_by_validity,
};
use squeal_text::detail::code::{CodeStatus, code_status_lines, coverage_status_lines};
use squeal_text::detail::commit::{CommitLine, commit_hidden_parts, commit_lines};
use squeal_text::detail::config::{ConfigView, config_problems_line, ignored_config_lines};
use squeal_text::detail::full_suite::{FullSuiteHeader, full_suite_text};
use squeal_text::detail::identity::{
    IdentityView, RevisionCommit, revision_text, short_commit, status_revision_text, worktree_line,
};
use squeal_text::detail::imports::{ImportsView, import_default_lines, import_lines};
use squeal_text::detail::lint::{LintStatus, lint_status_part};
use squeal_text::detail::remote::{UnlistedView, container_lines, remote_lines, unlisted_text};
use squeal_text::detail::runtime::{RuntimeFilesStatus, runtime_files_lines};
use squeal_text::detail::shared::{SharedStatus, node_mismatch_lines, squeal_mismatch_lines};
use squeal_text::detail::unknown_files::{
    UnknownTestFile, UnknownTestFiles, unknown_file_text, unknown_files_lines,
};

/// A required argument: missing or of the wrong type fails with its path.
fn req<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> T {
    let path = format!("input.{key}");
    let value = input.get(key).unwrap_or_else(|| panic!("{path}: missing"));
    read(value, &path).unwrap_or_else(|e| panic!("{e}"))
}

/// An optional argument (`key?: T`): missing is `None`; `null` or another type fails.
fn opt<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> Option<T> {
    input.get(key)?;
    Some(req(input, key, read))
}

/// A required nullable argument (`key: T | null`).
fn nullable<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> Option<T> {
    req(input, key, |v, w| {
        if v.is_null() {
            Ok(None)
        } else {
            read(v, w).map(Some)
        }
    })
}

/// The generator's `{"$num": "NaN"}` back to the double JSON has no form for.
fn revive(value: Value) -> Value {
    match value {
        Value::Object(o) => {
            if o.len() == 1
                && let Some(Value::String(n)) = o.get("$num")
            {
                return Value::Real(match n.as_str() {
                    Some("NaN") => f64::NAN,
                    Some("Infinity") => f64::INFINITY,
                    Some("-Infinity") => f64::NEG_INFINITY,
                    Some("-0") => -0.0,
                    other => panic!("unknown $num {other:?}"),
                });
            }
            let mut out = Object::new();
            for (k, v) in o.iter() {
                out.insert(k.clone(), revive(v.clone()));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(revive).collect()),
        other => other,
    }
}

const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../test/contracts/status-detail/detail.jsonl"
);

/// The signs `localeCompare` gave for the case's pairs.
struct Recorded(Vec<(JsString, JsString, f64)>);

impl Recorded {
    fn of(line: &Value) -> Self {
        let Some(pairs) = line.get("collation") else {
            return Recorded(Vec::new());
        };
        let pairs = list(pairs, "collation", |v, w| {
            let items = v.as_array().expect("a [a, b, sign] triple");
            assert_eq!(items.len(), 3, "{w}: a [a, b, sign] triple");
            Ok((
                text(&items[0], w)?,
                text(&items[1], w)?,
                number(&items[2], w)?,
            ))
        })
        .unwrap();
        Recorded(pairs)
    }

    fn compare(&self, a: &JsString, b: &JsString) -> Ordering {
        let (_, _, sign) = self
            .0
            .iter()
            .find(|(x, y, _)| x == a && y == b)
            .unwrap_or_else(|| panic!("no localeCompare sign recorded for {a} and {b}"));
        sign.partial_cmp(&0.0).unwrap()
    }
}

fn s(text: impl Into<JsString>) -> Value {
    Value::String(text.into())
}

fn texts_value<T: Into<JsString>>(lines: Vec<T>) -> Value {
    Value::Array(lines.into_iter().map(s).collect())
}

/// What a case gave: its value, or TypeScript's `RangeError` where `toISOString` throws.
fn or_throws(result: Result<Value, InvalidTime>) -> Value {
    result.unwrap_or_else(|InvalidTime| {
        let mut o = Object::new();
        o.insert("throws", s("RangeError: Invalid time value"));
        Value::Object(o)
    })
}

fn counts_value(c: KnownFailureCounts) -> Value {
    let mut o = Object::new();
    o.insert("current", Value::Real(c.current));
    o.insert("pending", Value::Real(c.pending));
    o.insert("stale", Value::Real(c.stale));
    Value::Object(o)
}

/// The `validity` of each `{validity, ...}` item of `input.failures`.
fn validities(i: &Value) -> Vec<(Validity, Option<JsString>)> {
    req(i, "failures", |v, w| {
        list(v, w, |item, w| {
            let validity = req(item, "validity", Validity::decode);
            let id = opt(item, "id", text);
            let _ = w;
            Ok((validity, id))
        })
    })
}

/// The port's output for one case, as a JSON value.
fn run(kind: &str, i: &Value, collation: &Recorded) -> Value {
    let command = || req(i, "command", text);
    let collate = |a: &JsString, b: &JsString| collation.compare(a, b);
    match kind {
        "countedText" => s(counted_text(
            req(i, "count", number),
            &req(i, "label", text).to_string(),
            opt(i, "fileLevel", number),
        )),
        "partsSuffix" => s(parts_suffix(
            req(i, "count", number),
            opt(i, "fileLevel", number),
            opt(i, "word", text).map(|w| w.to_string()).as_deref(),
        )),
        "failureCountText" => s(failure_count_text(&req(i, "checks", |v, w| {
            list(v, w, CheckId::decode)
        }))),
        "splitByValidity" => {
            let split = split_by_validity(&validities(i), |(v, _)| *v);
            let ids = |items: Vec<(Validity, Option<JsString>)>| {
                Value::Array(items.into_iter().map(|(_, id)| s(id.unwrap())).collect())
            };
            let mut o = Object::new();
            o.insert("current", ids(split.current));
            o.insert("pending", ids(split.pending));
            o.insert("stale", ids(split.stale));
            Value::Object(o)
        }
        "knownFailureCounts" => {
            let v: Vec<Validity> = validities(i).into_iter().map(|(v, _)| v).collect();
            counts_value(known_failure_counts(&v))
        }
        "earlierFailuresLines" => texts_value(earlier_failures_lines(req(
            i,
            "counts",
            KnownFailureCounts::decode,
        ))),
        "notCurrentText" => s(not_current_text(&req(
            i,
            "header",
            NotCurrentHeader::decode,
        ))),
        "fullSuiteText" => s(full_suite_text(
            &req(i, "header", FullSuiteHeader::decode),
            &command(),
        )),
        "revisionText" => s(revision_text(
            req(i, "revision", number),
            opt(i, "commit", RevisionCommit::decode).as_ref(),
        )),
        "statusRevisionText" => s(status_revision_text(&req(i, "s", IdentityView::decode))),
        "worktreeLine" => s(worktree_line(&req(i, "s", IdentityView::decode))),
        "shortCommit" => s(short_commit(nullable(i, "commit", text).as_ref())),
        "remoteLines" => {
            let remote = req(i, "s", |v, w| {
                squeal_text::decode::Fields::of(v, w)?.opt("remote", text)
            });
            texts_value(remote_lines(remote.as_ref()))
        }
        "unlistedText" => s(unlisted_text(
            &req(i, "s", UnlistedView::decode),
            &req(i, "fallback", text),
        )),
        "containerLines" => {
            let containers = req(i, "s", |v, w| {
                squeal_text::decode::Fields::of(v, w)?.opt("containers", text)
            });
            texts_value(container_lines(containers.as_ref()))
        }
        "commitLines" => texts_value(commit_lines(
            opt(i, "line", CommitLine::decode).as_ref(),
            req(i, "full", boolean),
        )),
        "commitHiddenParts" => texts_value(commit_hidden_parts(
            opt(i, "line", CommitLine::decode).as_ref(),
        )),
        "importLines" => texts_value(import_lines(
            req(i, "s", ImportsView::decode).imports.as_deref(),
        )),
        "importDefaultLines" => {
            texts_value(import_default_lines(&req(i, "s", ImportsView::decode)))
        }
        "nodeMismatchLines" => texts_value(node_mismatch_lines(
            opt(i, "shared", SharedStatus::decode).as_ref(),
            &command(),
        )),
        "squealMismatchLines" => texts_value(squeal_mismatch_lines(
            opt(i, "shared", SharedStatus::decode).as_ref(),
            req(i, "full", boolean),
        )),
        "codeStatusLines" | "coverageStatusLines" => {
            let code = req(i, "s", |v, w| {
                squeal_text::decode::Fields::of(v, w)?.opt("code", CodeStatus::decode)
            });
            texts_value(if kind == "codeStatusLines" {
                code_status_lines(code.as_ref(), &command())
            } else {
                coverage_status_lines(code.as_ref(), &command())
            })
        }
        "lintStatusPart" => {
            let lint = req(i, "s", |v, w| {
                squeal_text::decode::Fields::of(v, w)?.opt("lint", LintStatus::decode)
            });
            texts_value(lint_status_part(lint.as_ref(), &command()))
        }
        "ignoredConfigLines" => texts_value(ignored_config_lines(
            &req(i, "result", ConfigView::decode),
            &command(),
            &req(i, "own", text),
        )),
        "configProblemsLine" => texts_value(config_problems_line(
            &req(i, "result", ConfigView::decode),
            &command(),
        )),
        "unknownFilesLines" => {
            let listed = req(i, "s", |v, w| {
                squeal_text::decode::Fields::of(v, w)?
                    .opt("unknownTestFiles", UnknownTestFiles::decode)
            });
            texts_value(unknown_files_lines(listed.as_ref()))
        }
        "unknownFileText" => s(unknown_file_text(&req(i, "f", UnknownTestFile::decode))),
        "runtimeFilesLines" => texts_value(runtime_files_lines(
            opt(i, "status", RuntimeFilesStatus::decode).as_ref(),
        )),
        "detailLines" => or_throws(
            detail_lines(
                &req(i, "s", DetailView::decode),
                req(i, "now", number),
                &command(),
                req(i, "allNotes", boolean),
                &collate,
            )
            .map(texts_value),
        ),
        "hiddenParts" => or_throws(
            hidden_parts(&req(i, "s", DetailView::decode), &command(), &collate).map(texts_value),
        ),
        other => panic!("no port for kind {other}"),
    }
}

#[test]
fn every_golden_line_is_reproduced() {
    let golden = std::fs::read_to_string(GOLDEN).expect("the golden file");
    let mut lines = golden.lines();
    let header = squeal_json::parse(lines.next().expect("a header")).unwrap();
    assert_eq!(header["contract"].as_str(), Some("status-detail"));
    let mut failures = Vec::new();
    let mut count = 0;
    for line in lines {
        let case = squeal_json::parse(line).unwrap();
        let kind = case["kind"].as_str().unwrap().to_owned();
        let name = case["name"].to_owned();
        let input = revive(case["input"].clone());
        let collation = Recorded::of(&case);
        let actual = std::panic::catch_unwind(|| run(&kind, &input, &collation));
        let expected = squeal_json::to_string(&case["output"]);
        match actual {
            Ok(value) if squeal_json::to_string(&value) == expected => {}
            Ok(value) => failures.push(format!(
                "{kind} {name:?}\n  expected {expected}\n  actual   {}",
                squeal_json::to_string(&value)
            )),
            Err(_) => failures.push(format!("{kind} {name:?}: panicked")),
        }
        count += 1;
    }
    assert!(count >= 215, "only {count} cases");
    assert!(
        failures.is_empty(),
        "{} of {count} cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
