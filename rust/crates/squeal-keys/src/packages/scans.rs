//! Lazy scans (`package-scans.ts`), cached for the lifetime of one install.
use super::{EntryKind, Install};
use crate::js::is_js_whitespace;
use squeal_json::JsString;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub(super) struct Scans {
    types_only: HashMap<String, bool>,
    // Only identities a runtime closure has visited are scanned for opacity.
    locations: HashMap<JsString, String>,
    opaque: HashMap<String, bool>,
}

impl Scans {
    pub fn types_only(&mut self, install: &Install, folder: &str) -> bool {
        *self
            .types_only
            .entry(folder.into())
            .or_insert_with(|| !scan(install, folder, false))
    }

    pub fn runtime(&mut self, identity: &JsString, folder: String) {
        self.locations.insert(identity.clone(), folder);
    }

    pub fn opaque(&mut self, install: &Install, identity: &JsString) -> bool {
        let Some(folder) = self.locations.get(identity) else {
            return false;
        };
        *self
            .opaque
            .entry(folder.clone())
            .or_insert_with(|| scan(install, folder, true))
    }
}

fn scan(install: &Install, folder: &str, opaque: bool) -> bool {
    let mut stack = vec![install.path(folder)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = install.source.entries(&dir) else {
            return true;
        };
        for (name, kind) in entries {
            if name == "node_modules" {
                continue;
            }
            if kind == EntryKind::Directory {
                stack.push(format!("{dir}/{name}"));
            } else if !opaque {
                if runtime(&name) {
                    return true;
                }
            } else if kind == EntryKind::File && code(&name) {
                let Ok(Some(bytes)) = install.source.read(&format!("{dir}/{name}")) else {
                    return true;
                };
                if opaque_reference(&String::from_utf8_lossy(&bytes)) {
                    return true;
                }
            }
        }
    }
    false
}

fn declaration(name: &str) -> bool {
    [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

fn runtime(name: &str) -> bool {
    if name == "package.json" || declaration(name.strip_suffix(".map").unwrap_or(name)) {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if [".md", ".markdown", ".txt"]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
    {
        return false;
    }
    // The documentation name rule ends in (?:[.-].*)?$ without dotAll.
    if lower.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return true;
    }
    !matches!(
        lower.split(['.', '-']).next(),
        Some(
            "license"
                | "licence"
                | "readme"
                | "changelog"
                | "notice"
                | "authors"
                | "history"
                | "copying"
        )
    )
}

fn code(name: &str) -> bool {
    if declaration(name) {
        return false;
    }
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    let ext = ext.strip_suffix('x').unwrap_or(ext);
    matches!(ext.strip_prefix(['c', 'm']).unwrap_or(ext), "ts" | "js")
}

// Match equal quote delimiters without a backtracking search on package code.
fn opaque_reference(text: &str) -> bool {
    for (at, quote) in text.match_indices(['\'', '"', '`']) {
        let after = &text[at + 1..];
        let literal = after.strip_prefix("node:").unwrap_or(after);
        let matches = |name| {
            literal
                .strip_prefix(name)
                .is_some_and(|tail| tail.starts_with(quote))
        };
        if matches("child_process") || matches("worker_threads") {
            return true;
        }
        if !matches("module") && !matches("cluster") {
            continue;
        }
        if after.starts_with("node:") {
            return true;
        }
        let before = text[..at].trim_end_matches(is_js_whitespace);
        let caller = before
            .strip_suffix('(')
            .unwrap_or(before)
            .trim_end_matches(is_js_whitespace);
        if caller.ends_with("require") || caller.ends_with("getBuiltinModule") {
            return true;
        }
        if ["import", "from"].iter().any(|word| {
            caller.strip_suffix(word).is_some_and(|prefix| {
                !prefix.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        }) {
            return true;
        }
    }
    false
}
