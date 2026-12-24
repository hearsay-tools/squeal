//! The test files without a result, one by one (`unknownFilesLines`, `unknownFileText`,
//! `src/core/status/unknown-files.ts`, task 001-403). The reads that list them
//! (`unknownTestFilesOf`) are `squeal-status`'.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, boolean, list, number, only_true, text, texts};
use crate::js;
use crate::js::num;
use crate::views::TestFileRef;
use crate::words::{cap, plural, test_file_text};

/// `SUMMARY_MAX_CHARS` (`state/fingerprint.ts`): a reason is cut as a delivery cuts it.
pub const SUMMARY_MAX_CHARS: f64 = 300.0;

/// `UnknownTestFile`'s fields the line reads.
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownTestFile {
    pub test_file: TestFileRef,
    pub ran: bool,
    pub reason: Option<JsString>,
    pub samples: Vec<JsString>,
}

impl UnknownTestFile {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(UnknownTestFile {
            test_file: f.req("testFile", TestFileRef::decode)?,
            ran: f.req("ran", boolean)?,
            reason: f.nullable("reason", text)?,
            samples: f.req("samples", texts)?,
        })
    }
}

/// `UnknownTestFiles`.
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownTestFiles {
    pub total: f64,
    pub files: Vec<UnknownTestFile>,
    /// The daemon did not tell its queue, which may hold some of them.
    pub queue_unknown: bool,
}

impl UnknownTestFiles {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(UnknownTestFiles {
            total: f.req("total", number)?,
            files: f.req("files", |v, w| list(v, w, UnknownTestFile::decode))?,
            queue_unknown: f.opt("queueUnknown", only_true)?.is_some(),
        })
    }
}

/// `unknownFilesLines(s)`: the count, each file and why, and how many more.
pub fn unknown_files_lines(listed: Option<&UnknownTestFiles>) -> Vec<JsString> {
    let Some(listed) = listed else {
        return Vec::new();
    };
    let more = listed.total - listed.files.len() as f64;
    let queued = if listed.queue_unknown {
        "some may already be queued"
    } else {
        "none queued"
    };
    let mut out: Vec<JsString> = vec![
        format!(
            "Test files without a result: {} (nothing current at their inputs, {queued})",
            num(listed.total)
        )
        .into(),
    ];
    out.extend(listed.files.iter().map(|f| js!["  ", unknown_file_text(f)]));
    if more > 0.0 {
        out.push(format!("  and {}", plural(more, "more test file")).into());
    }
    out
}

/// `unknownFileText(f)`: `src/a.test.ts: no result: timed out after 600 s (paths: x, y)`.
pub fn unknown_file_text(f: &UnknownTestFile) -> JsString {
    let what = if f.ran {
        "ran, nothing recorded"
    } else {
        "no result"
    };
    let why = match &f.reason {
        None => "no reason was kept".into(),
        Some(reason) => cap(reason, SUMMARY_MAX_CHARS),
    };
    let samples = if f.samples.is_empty() {
        JsString::new()
    } else {
        js![" (paths: ", crate::js::join(&f.samples, ", "), ")"]
    };
    js![test_file_text(&f.test_file), ": ", what, ": ", why, samples]
}
