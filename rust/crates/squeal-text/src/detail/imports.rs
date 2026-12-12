//! `src/core/status/import-lines.ts` (spec 018 D4, D5, D15, D19): each import with `--full`,
//! and the default text's one line about the newest import.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, boolean, list, number, text, texts};
use crate::detail::ends_with;
use crate::detail::shared::SharedStatus;
use crate::js;
use crate::js::num;
use crate::words::plural;

/// `ImportNotCurrent`, in `REASONS`' order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImportNotCurrent {
    pub same_key_kept: f64,
    pub same_key_not_adopted: f64,
    pub environment: f64,
    pub closure: f64,
    pub observed: f64,
    pub keys_pending: f64,
    pub content: f64,
    pub no_key: f64,
}

impl ImportNotCurrent {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(ImportNotCurrent {
            same_key_kept: f.req("sameKeyKept", number)?,
            same_key_not_adopted: f.req("sameKeyNotAdopted", number)?,
            environment: f.req("environment", number)?,
            closure: f.req("closure", number)?,
            observed: f.req("observed", number)?,
            keys_pending: f.req("keysPending", number)?,
            content: f.req("content", number)?,
            no_key: f.req("noKey", number)?,
        })
    }
}

/// `ImportNode`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportNode {
    pub exported: JsString,
    pub here: JsString,
    pub only: bool,
}

/// `ImportStatus`'s fields the lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportStatus {
    pub source: JsString,
    pub current_results: f64,
    pub test_files: f64,
    pub current_files: f64,
    pub not_current: ImportNotCurrent,
    pub environment_differences: Vec<JsString>,
    pub node: Option<ImportNode>,
    /// `noKeyInputs`: each path and its reason.
    pub no_key_inputs: Option<Vec<(JsString, JsString)>>,
}

impl ImportStatus {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let node = |v: &Value, w: &str| {
            let n = Fields::of(v, w)?;
            Ok(ImportNode {
                exported: n.req("exported", text)?,
                here: n.req("here", text)?,
                only: n.req("only", boolean)?,
            })
        };
        let input = |v: &Value, w: &str| {
            let n = Fields::of(v, w)?;
            Ok((n.req("path", text)?, n.req("reason", text)?))
        };
        Ok(ImportStatus {
            source: f.req("source", text)?,
            current_results: f.req("currentResults", number)?,
            test_files: f.req("testFiles", number)?,
            current_files: f.req("currentFiles", number)?,
            not_current: f.req("notCurrent", ImportNotCurrent::decode)?,
            environment_differences: f.req("environmentDifferences", texts)?,
            node: f.opt("node", node)?,
            no_key_inputs: f.opt("noKeyInputs", |v, w| list(v, w, input))?,
        })
    }
}

/// The snapshot fields the import lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportsView {
    pub imports: Option<Vec<ImportStatus>>,
    pub newest_import: Option<ImportStatus>,
    pub shared: Option<SharedStatus>,
}

impl ImportsView {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(ImportsView {
            imports: f.opt("imports", |v, w| list(v, w, ImportStatus::decode))?,
            newest_import: f.opt("newestImport", ImportStatus::decode)?,
            shared: f.opt("shared", SharedStatus::decode)?,
        })
    }
}

/// `NO_COVERAGE`.
const NO_COVERAGE: &str = "  Imported files have no coverage record until they run here";

/// `ONLY_ACCEPTED`.
const ONLY_ACCEPTED: &str =
    " (only in fields an imported pass may differ in, but the import kept the export's keys)";

/// `DEFAULT_SHOWN`.
const DEFAULT_SHOWN: usize = 2;

/// `importLines(s)`: per import, its head and, when any file is not current, its reasons.
pub fn import_lines(imports: Option<&[ImportStatus]>) -> Vec<JsString> {
    let mut out = Vec::new();
    for i in imports.unwrap_or_default() {
        out.push(js![
            "Imported: ",
            num(i.current_files),
            " of ",
            plural(i.test_files, "test file"),
            " current from ",
            i.source,
            " (",
            plural(i.current_results, "current result"),
            ")"
        ]);
        let n = &i.not_current;
        let reasons: [(f64, &str, JsString); 8] = [
            (
                n.same_key_kept,
                "another result kept at the same key",
                JsString::new(),
            ),
            (n.same_key_not_adopted, "not adopted yet", JsString::new()),
            (n.environment, "environment differs", environment_text(i)),
            (n.closure, "closure list differs", JsString::new()),
            (n.observed, "observed set differs", JsString::new()),
            (
                n.keys_pending,
                "waiting for keys after the import",
                JsString::new(),
            ),
            (n.content, "content differs", JsString::new()),
            (n.no_key, "no local key yet", missing_text(i)),
        ];
        let named: Vec<JsString> = reasons
            .iter()
            .filter(|(count, _, _)| *count != 0.0)
            .map(|(count, words, named)| js![num(*count), " ", *words, named])
            .collect();
        if !named.is_empty() {
            out.push(js!["  Not current: ", crate::js::join(&named, ", ")]);
        }
        if i.current_files != 0.0 {
            out.push(NO_COVERAGE.into());
        }
    }
    out
}

/// `importDefaultLines(s)`: the newest import's line, only when its environment keeps a file
/// apart with a difference an imported pass may not have.
pub fn import_default_lines(s: &ImportsView) -> Vec<JsString> {
    let newest = s
        .imports
        .as_ref()
        .and_then(|list| list.first())
        .or(s.newest_import.as_ref());
    let Some(i) = newest else {
        return Vec::new();
    };
    if i.not_current.environment == 0.0 {
        return Vec::new();
    }
    let node = if s.shared.as_ref().and_then(|sh| sh.node.as_ref()).is_none() {
        None
    } else {
        i.node.as_ref()
    };
    let named: Vec<JsString> = i
        .environment_differences
        .iter()
        .filter(|d| node.is_none_or(|n| !is_node(d, n)))
        .cloned()
        .collect();
    if named.is_empty() || node.is_some_and(|n| n.only) {
        return Vec::new();
    }
    let n = &i.not_current;
    let matching = i.current_files + n.same_key_kept + n.same_key_not_adopted;
    let verb = if matching == 1.0 { "matches" } else { "match" };
    vec![js![
        "Imported results from ",
        i.source,
        ": ",
        num(matching),
        " of ",
        plural(i.test_files, "test file"),
        " ",
        verb,
        " this worktree; the environment differs for ",
        num(n.environment),
        listed(&named)
    ]]
}

/// `environmentText(i)`.
fn environment_text(i: &ImportStatus) -> JsString {
    let named = &i.environment_differences;
    if named.is_empty() {
        ONLY_ACCEPTED.into()
    } else {
        js![" (", crate::js::join(named, "; "), ")"]
    }
}

/// `missingText(i)`.
fn missing_text(i: &ImportStatus) -> JsString {
    let named = i.no_key_inputs.as_deref().unwrap_or_default();
    if named.is_empty() {
        return JsString::new();
    }
    let parts: Vec<JsString> = named
        .iter()
        .map(|(path, reason)| js![path, " ", reason])
        .collect();
    js![" (", crate::js::join(&parts, "; "), ")"]
}

/// `listed(named)`: ` (a; b; 3 more in squeal status --full)`.
fn listed(named: &[JsString]) -> JsString {
    let shown = crate::js::join(&named[..named.len().min(DEFAULT_SHOWN)], "; ");
    let more = if named.len() > DEFAULT_SHOWN {
        format!(
            "; {} more in squeal status --full",
            named.len() - DEFAULT_SHOWN
        )
    } else {
        String::new()
    };
    js![" (", shown, more, ")"]
}

/// `isNode(difference, node)`: D19's Node difference, alone or after a project's `: `.
fn is_node(difference: &JsString, node: &ImportNode) -> bool {
    let text = js![
        "Node ",
        node.exported,
        " in the export, ",
        node.here,
        " here"
    ];
    *difference == text || ends_with(difference, &js![": ", text])
}
