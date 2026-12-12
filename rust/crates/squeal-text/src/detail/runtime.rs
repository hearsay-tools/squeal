//! The runtime files' lines (`runtimeFilesLines`, `src/core/status/runtime-files.ts`, row
//! 026-105). The read that makes the status (`runtimeFilesStatus`) is `squeal-sections`'.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, boolean, list, text, texts};
use crate::js;
use crate::views::TestFileRef;

/// `AppliedRuntimeReader`'s fields the lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeReader {
    pub test_file: TestFileRef,
    pub paths: Vec<JsString>,
    /// `conflicts`: each path and its reason.
    pub conflicts: Vec<(JsString, JsString)>,
}

/// `RuntimeFilesStatus`.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeFilesStatus {
    pub pending: bool,
    pub readers: Vec<RuntimeReader>,
    pub notes: Vec<JsString>,
}

impl RuntimeFilesStatus {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let conflict = |v: &Value, w: &str| {
            let c = Fields::of(v, w)?;
            Ok((c.req("path", text)?, c.req("reason", text)?))
        };
        let reader = |v: &Value, w: &str| {
            let r = Fields::of(v, w)?;
            Ok(RuntimeReader {
                test_file: r.req("testFile", TestFileRef::decode)?,
                paths: r.req("paths", texts)?,
                conflicts: r.req("conflicts", |v, w| list(v, w, conflict))?,
            })
        };
        Ok(RuntimeFilesStatus {
            pending: f.req("pending", boolean)?,
            readers: f.req("readers", |v, w| list(v, w, reader))?,
            notes: f.req("notes", texts)?,
        })
    }
}

/// `runtimeFilesLines(status)`: one line per path and reason with its test files, the notes,
/// and that cached results prove no server alive.
pub fn runtime_files_lines(status: Option<&RuntimeFilesStatus>) -> Vec<JsString> {
    let Some(status) = status else {
        return Vec::new();
    };
    let prefix = if status.pending {
        "Last applied runtime file"
    } else {
        "Runtime file"
    };
    // The heads in first-seen order, each with its test files by `testFileId` in first-seen
    // order; a later file of the same id replaces the earlier in place, as `Map.set` does.
    let mut groups: Vec<(JsString, Vec<(JsString, TestFileRef)>)> = Vec::new();
    let mut add = |head: JsString, file: &TestFileRef| {
        let at = groups
            .iter()
            .position(|(h, _)| *h == head)
            .unwrap_or_else(|| {
                groups.push((head, Vec::new()));
                groups.len() - 1
            });
        let files = &mut groups[at].1;
        let id = test_file_id(file);
        match files.iter_mut().find(|(other, _)| *other == id) {
            Some(same) => same.1 = file.clone(),
            None => files.push((id, file.clone())),
        }
    };
    for reader in &status.readers {
        for path in &reader.paths {
            add(
                js![prefix, ": ", path, " (observed bytes excluded by policy)"],
                &reader.test_file,
            );
        }
        for (path, reason) in &reader.conflicts {
            add(
                js!["Runtime file conflict: ", path, " (", reason, ")"],
                &reader.test_file,
            );
        }
    }
    let mut out: Vec<JsString> = Vec::new();
    if status.pending {
        out.push("Runtime files: pending policy; classification is unverified".into());
    }
    out.extend(groups.iter().map(|(head, files)| {
        let files: Vec<TestFileRef> = files.iter().map(|(_, f)| f.clone()).collect();
        js![head, readers_suffix(&files)]
    }));
    out.extend(status.notes.iter().cloned());
    out.push("Cached test results do not prove a runtime server is alive.".into());
    out
}

/// `testFileId(ref)` (`keys/reverse-index.ts`): `project\0path`, the key a test file's map
/// entry is under.
fn test_file_id(file: &TestFileRef) -> JsString {
    js![file.project, "\0", file.path]
}

/// `readersSuffix(files)`: ` [project:path]` for one, else the count and the named projects,
/// distinct and sorted by code unit.
fn readers_suffix(files: &[TestFileRef]) -> JsString {
    if let [only] = files {
        return js![" [", only.project, ":", only.path, "]"];
    }
    let mut projects: Vec<JsString> = Vec::new();
    for f in files {
        if !projects.contains(&f.project) {
            projects.push(f.project.clone());
        }
    }
    projects.retain(|p| !p.is_empty());
    projects.sort();
    let named = if projects.is_empty() {
        JsString::new()
    } else {
        js![" [", crate::js::join(&projects, ", "), "]"]
    };
    js![" for ", files.len().to_string(), " test files", named]
}
