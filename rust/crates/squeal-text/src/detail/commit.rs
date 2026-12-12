//! `src/core/status/commit-lines.ts` (spec 019 D5, rows 019-16, 019-37, 019-39): the newest
//! commit report's line and, with `--full`, each test file not determined for the commit.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, list, number, only_true, text, texts};
use crate::detail::and_text;
use crate::js;
use crate::views::TestFileRef;
use crate::words::{plural, test_file_text};

/// `NotDeterminedTestFile`.
#[derive(Debug, Clone, PartialEq)]
pub struct NotDeterminedTestFile {
    pub file: TestFileRef,
    pub through: Vec<JsString>,
    pub more: Option<f64>,
    pub deleted: bool,
    pub unanswered: Option<Vec<JsString>>,
}

impl NotDeterminedTestFile {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(NotDeterminedTestFile {
            file: TestFileRef {
                project: f.req("project", text)?,
                path: f.req("path", text)?,
            },
            through: f.req("through", texts)?,
            more: f.opt("more", number)?,
            deleted: f.opt("deleted", only_true)?.is_some(),
            unanswered: f.opt("unanswered", texts)?,
        })
    }
}

/// `CommitLine`'s fields the lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct CommitLine {
    pub text: JsString,
    /// `notDetermined`: its `count` and its `files`.
    pub not_determined: Option<(f64, Vec<NotDeterminedTestFile>)>,
}

impl CommitLine {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let nd = |v: &Value, w: &str| {
            let n = Fields::of(v, w)?;
            Ok((
                n.req("count", number)?,
                n.req("files", |v, w| list(v, w, NotDeterminedTestFile::decode))?,
            ))
        };
        Ok(CommitLine {
            text: f.req("text", text)?,
            not_determined: f.opt("notDetermined", nd)?,
        })
    }
}

/// `commitLines(line, full)`.
pub fn commit_lines(line: Option<&CommitLine>, full: bool) -> Vec<JsString> {
    let Some(line) = line else {
        return Vec::new();
    };
    let Some((count, files)) = line.not_determined.as_ref().filter(|_| full) else {
        return vec![line.text.clone()];
    };
    let more = count - files.len() as f64;
    let mut out = vec![line.text.clone()];
    out.extend(files.iter().map(|f| js!["  ", not_determined_text(f)]));
    if more > 0.0 {
        out.push(format!("  {} not determined", plural(more, "more test file")).into());
    }
    out
}

/// `commitHiddenParts(line)`: the `More:` line's part for the commit line.
pub fn commit_hidden_parts(line: Option<&CommitLine>) -> Vec<String> {
    let count = line
        .and_then(|l| l.not_determined.as_ref())
        .map_or(0.0, |(count, _)| *count);
    if count == 0.0 {
        return Vec::new();
    }
    vec![format!(
        "the commit's {} not determined",
        plural(count, "test file")
    )]
}

/// `notDeterminedText(file)`.
fn not_determined_text(file: &NotDeterminedTestFile) -> JsString {
    let name = js![test_file_text(&file.file), " is not determined"];
    if file.deleted || file.through.is_empty() {
        return js![name, ": the working tree deleted it"];
    }
    let silent = file.unanswered.clone().unwrap_or_default();
    let more = file.more.unwrap_or(0.0);
    let tail: Vec<JsString> = if more > 0.0 {
        vec![plural(more, "more path").into()]
    } else {
        Vec::new()
    };
    let differ: Vec<JsString> = file
        .through
        .iter()
        .filter(|p| !silent.contains(p))
        .cloned()
        .collect();
    let paths: Vec<JsString> = if silent.is_empty() {
        differ.into_iter().chain(tail.iter().cloned()).collect()
    } else {
        differ
    };
    let verb = if paths.len() == 1 {
        "differs"
    } else {
        "differ"
    };
    let mut parts: Vec<JsString> = Vec::new();
    if !paths.is_empty() {
        parts.push(js![and_text(&paths), " ", verb, " from the commit"]);
    }
    if !silent.is_empty() {
        parts.push(js!["git did not answer for ", and_text(&silent)]);
        if more > 0.0 {
            parts.push(js![tail[0], " not shown"]);
        }
    }
    js![name, ": ", crate::js::join(&parts, "; ")]
}
