//! The port's output for one `status-detail` case: its input's fields read strictly through
//! [`Fields`], so a missing argument or one of the wrong type is an error naming `input.<key>`.

use std::cmp::Ordering;

use squeal_json::{JsString, Object, Value};
use squeal_text::check::CheckId;
use squeal_text::daemon::InvalidTime;
use squeal_text::decode::{Decoded, Fields, boolean, list, number, text, wrong};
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

/// The signs `localeCompare` gave for the case's pairs.
pub struct Recorded(Vec<(JsString, JsString, f64)>);

/// `[a, b, sign]` at `what`, each read with its index in the path.
fn triple(value: &Value, what: &str) -> Decoded<(JsString, JsString, f64)> {
    match value.as_array().map(Vec::as_slice) {
        Some([a, b, sign]) => Ok((
            text(a, &format!("{what}[0]"))?,
            text(b, &format!("{what}[1]"))?,
            number(sign, &format!("{what}[2]"))?,
        )),
        _ => Err(wrong(what, value)),
    }
}

impl Recorded {
    /// `collation?: [a, b, sign][]`; missing is a case no comparison may use.
    pub fn of(line: &Fields) -> Decoded<Self> {
        let pairs = line.opt("collation", |v, w| list(v, w, triple))?;
        Ok(Recorded(pairs.unwrap_or_default()))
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

/// The `validity` and `id?` of each `{validity, ...}` item of `input.failures`.
fn validities(i: &Fields) -> Decoded<Vec<(Validity, Option<JsString>)>> {
    i.req("failures", |v, w| {
        list(v, w, |item, w| {
            let item = Fields::of(item, w)?;
            Ok((
                item.req("validity", Validity::decode)?,
                item.opt("id", text)?,
            ))
        })
    })
}

/// The port's output for one case, as a JSON value.
pub fn run(kind: &str, i: &Fields, collation: &Recorded) -> Decoded<Value> {
    let command = || i.req("command", text);
    let collate = |a: &JsString, b: &JsString| collation.compare(a, b);
    Ok(match kind {
        "countedText" => s(counted_text(
            i.req("count", number)?,
            &i.req("label", text)?.to_string(),
            i.opt("fileLevel", number)?,
        )),
        "partsSuffix" => s(parts_suffix(
            i.req("count", number)?,
            i.opt("fileLevel", number)?,
            i.opt("word", text)?.map(|w| w.to_string()).as_deref(),
        )),
        "failureCountText" => s(failure_count_text(
            &i.req("checks", |v, w| list(v, w, CheckId::decode))?,
        )),
        "splitByValidity" => {
            let split = split_by_validity(&validities(i)?, |(v, _)| *v);
            let ids = |items: Vec<(Validity, Option<JsString>)>| {
                Value::Array(
                    items
                        .into_iter()
                        .map(|(_, id)| s(id.expect("input.failures[]: every item has an id")))
                        .collect(),
                )
            };
            let mut o = Object::new();
            o.insert("current", ids(split.current));
            o.insert("pending", ids(split.pending));
            o.insert("stale", ids(split.stale));
            Value::Object(o)
        }
        "knownFailureCounts" => {
            let v: Vec<Validity> = validities(i)?.into_iter().map(|(v, _)| v).collect();
            counts_value(known_failure_counts(&v))
        }
        "earlierFailuresLines" => texts_value(earlier_failures_lines(
            i.req("counts", KnownFailureCounts::decode)?,
        )),
        "notCurrentText" => s(not_current_text(
            &i.req("header", NotCurrentHeader::decode)?,
            &"squeal".into(),
        )),
        "fullSuiteText" => s(full_suite_text(
            &i.req("header", FullSuiteHeader::decode)?,
            &command()?,
        )),
        "revisionText" => s(revision_text(
            i.req("revision", number)?,
            i.opt("commit", RevisionCommit::decode)?.as_ref(),
        )),
        "statusRevisionText" => s(status_revision_text(&i.req("s", IdentityView::decode)?)),
        "worktreeLine" => s(worktree_line(&i.req("s", IdentityView::decode)?)),
        "shortCommit" => s(short_commit(i.nullable("commit", text)?.as_ref())),
        "remoteLines" => {
            let remote = i.req("s", |v, w| Fields::of(v, w)?.opt("remote", text))?;
            texts_value(remote_lines(remote.as_ref()))
        }
        "unlistedText" => s(unlisted_text(
            &i.req("s", UnlistedView::decode)?,
            &i.req("fallback", text)?,
        )),
        "containerLines" => {
            let containers = i.req("s", |v, w| Fields::of(v, w)?.opt("containers", text))?;
            texts_value(container_lines(containers.as_ref()))
        }
        "commitLines" => texts_value(commit_lines(
            i.opt("line", CommitLine::decode)?.as_ref(),
            i.req("full", boolean)?,
        )),
        "commitHiddenParts" => texts_value(commit_hidden_parts(
            i.opt("line", CommitLine::decode)?.as_ref(),
        )),
        "importLines" => texts_value(import_lines(
            i.req("s", ImportsView::decode)?.imports.as_deref(),
        )),
        "importDefaultLines" => {
            texts_value(import_default_lines(&i.req("s", ImportsView::decode)?))
        }
        "nodeMismatchLines" => texts_value(node_mismatch_lines(
            i.opt("shared", SharedStatus::decode)?.as_ref(),
            &command()?,
        )),
        "squealMismatchLines" => texts_value(squeal_mismatch_lines(
            i.opt("shared", SharedStatus::decode)?.as_ref(),
            i.req("full", boolean)?,
        )),
        "codeStatusLines" | "coverageStatusLines" => {
            let code = i.req("s", |v, w| {
                Fields::of(v, w)?.opt("code", CodeStatus::decode)
            })?;
            texts_value(if kind == "codeStatusLines" {
                code_status_lines(code.as_ref(), &command()?)
            } else {
                coverage_status_lines(code.as_ref(), &command()?)
            })
        }
        "lintStatusPart" => {
            let lint = i.req("s", |v, w| {
                Fields::of(v, w)?.opt("lint", LintStatus::decode)
            })?;
            texts_value(lint_status_part(lint.as_ref(), &command()?))
        }
        "ignoredConfigLines" => texts_value(ignored_config_lines(
            &i.req("result", ConfigView::decode)?,
            &command()?,
            &i.req("own", text)?,
        )),
        "configProblemsLine" => texts_value(config_problems_line(
            &i.req("result", ConfigView::decode)?,
            &command()?,
        )),
        "unknownFilesLines" => {
            let listed = i.req("s", |v, w| {
                Fields::of(v, w)?.opt("unknownTestFiles", UnknownTestFiles::decode)
            })?;
            texts_value(unknown_files_lines(listed.as_ref()))
        }
        "unknownFileText" => s(unknown_file_text(&i.req("f", UnknownTestFile::decode)?)),
        "runtimeFilesLines" => texts_value(runtime_files_lines(
            i.opt("status", RuntimeFilesStatus::decode)?.as_ref(),
        )),
        "detailLines" => or_throws(
            detail_lines(
                &i.req("s", DetailView::decode)?,
                i.req("now", number)?,
                &command()?,
                i.req("allNotes", boolean)?,
                &collate,
            )
            .map(texts_value),
        ),
        "hiddenParts" => or_throws(
            hidden_parts(&i.req("s", DetailView::decode)?, &command()?, &collate).map(texts_value),
        ),
        other => panic!("no port for kind {other}"),
    })
}
