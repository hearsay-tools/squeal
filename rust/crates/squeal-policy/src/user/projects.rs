//! `capacity.projects` of `user-config.ts` over valid text: a bad entry is one problem and is left
//! out, the others are kept, and two spellings of one root keep the tighter cap. Problems and
//! their order are the parsed object's. Each root is normalized once (`realpathSync`, else
//! `path.resolve`), as TypeScript does, and found again by a hash, so the work is linear in the
//! entries.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use squeal_json::JsString;

use super::cursor::{Cursor, Kind};
use super::stringify::stringify;
use crate::text::{js, number, positive_integer};

/// The kept entries: each normalized root with its cap, in first-kept order.
#[derive(Default)]
pub(super) struct Projects(pub Vec<(String, f64)>);

/// The object at `at`: its entries, with one problem per entry left out.
pub(super) fn projects(cursor: &Cursor<'_>, at: usize, problems: &mut Vec<JsString>) -> Projects {
    let mut kept: Vec<(String, f64)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for (root, entry) in cursor.members(at) {
        let at = js!("\"capacity.projects[", root, "]\"");
        if !root.to_string().starts_with('/') {
            problems.push(js!(at, " must name an absolute path; it is left out"));
            continue;
        }
        let slots = match entry_slots(cursor, entry) {
            Ok(slots) => slots,
            Err(why) => {
                problems.push(js!(at, " ", why, "; it is left out"));
                continue;
            }
        };
        let key = normalize(Path::new(&root.to_string()));
        match places.get(&key) {
            // Two spellings of one root: the tighter cap holds.
            Some(&place) => kept[place].1 = kept[place].1.min(slots),
            None => {
                places.insert(key.clone(), kept.len());
                kept.push((key, slots));
            }
        }
    }
    Projects(kept)
}

/// `entryProblem`: the entry's `slots`, or why it is left out.
fn entry_slots(cursor: &Cursor<'_>, entry: usize) -> Result<f64, String> {
    if cursor.kind(entry) != Kind::Object {
        let got = stringify(cursor.source(), entry);
        return Err(format!("must be {{ \"slots\": n }}, got {got}"));
    }
    let fields = cursor.members(entry);
    if let Some((unknown, _)) = fields.iter().find(|(key, _)| *key != "slots") {
        return Err(format!("has unknown key \"{unknown}\""));
    }
    let Some(&(_, slots)) = fields.first() else {
        return Err("\"slots\" must be a positive integer, got undefined".to_owned());
    };
    if cursor.kind(slots) == Kind::Scalar {
        let value = cursor.scalar(slots);
        if positive_integer(&value) {
            return Ok(number(&value).unwrap_or(0.0));
        }
    }
    let got = stringify(cursor.source(), slots);
    Err(format!("\"slots\" must be a positive integer, got {got}"))
}

/// `normalize` of `user-config.ts`: the real path when it resolves, else `path.resolve`.
pub(super) fn normalize(path: &Path) -> String {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| resolve(path));
    real.to_string_lossy().into_owned()
}

/// `path.resolve` of an absolute path: `.` and `..` by text, no trailing slash.
fn resolve(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}
