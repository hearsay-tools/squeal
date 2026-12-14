//! Version 4 coverage can be a whole deflated record or a manifest of
//! shared deflate pieces. A missing or mismatched piece is unread evidence.
use crate::items;
use miniz_oxide::inflate::decompress_to_vec;
use rusqlite::OptionalExtension;
use squeal_json::{JsString, Value, object};
use squeal_store::{Snapshot, decode::inflate_raw};
use std::collections::HashMap;

pub const VERSION: i64 = 4;

// Shared parts start with a non-final stored block. The daemon checks this
// canonical path prefix before trusting the manifest's reference to a part.
fn head(bytes: &[u8]) -> Option<&[u8]> {
    let [0, a, b, c, d, rest @ ..] = bytes else {
        return None;
    };
    let length = u16::from_le_bytes([*a, *b]);
    if u16::from_le_bytes([*c, *d]) != !length || rest.len() <= length as usize {
        return None;
    }
    Some(&rest[..length as usize])
}

fn part(bytes: &[u8]) -> Option<Value> {
    let stored = head(bytes)?;
    // Only shared pieces may end on a sync flush rather than a final block.
    let raw = inflate_raw(bytes).ok()?;
    let source = squeal_json::parse(&String::from_utf8_lossy(&raw)).ok()?;
    source["path"].as_js_str()?;
    let path = squeal_json::to_string(&source["path"]);
    (stored == format!(r#"{{"path":{path},"#).as_bytes()).then_some(source)
}

#[derive(Default)]
pub struct Records {
    parts: HashMap<i64, Option<Value>>,
    first: HashMap<JsString, Option<bool>>,
}
impl Records {
    pub fn first_line(&mut self, db: &Snapshot, id: &str, path: &JsString) -> Option<bool> {
        if let Some(first) = self.first.get(path) {
            return *first;
        }
        let json = db
            .connection()
            .query_row(
                "SELECT c.functions FROM files f JOIN counts c USING(blob,language,counter_version)
             WHERE f.worktree_id=? AND f.path=?",
                // TS reads JSON keys via json_each. A lone surrogate has no exact
                // TEXT key; binding its filesystem spelling would match U+FFFD.
                [id, path.as_str()?],
                |r| r.get::<_, String>(0),
            )
            .ok()?;
        let first = squeal_json::parse(&json)
            .ok()
            .map(|list| items(&list).iter().any(|f| f["range"]["startLine"] == 1));
        self.first.insert(path.to_owned(), first);
        first
    }
    pub fn get(&mut self, db: &Snapshot, key: &str) -> rusqlite::Result<Option<Value>> {
        let bytes = db
            .connection()
            .query_row(
                "SELECT record FROM coverage WHERE result_key=? AND provider_version=?",
                rusqlite::params![key, VERSION],
                |r| r.get::<_, Vec<u8>>(0),
            )
            .optional()?;
        let Some(bytes) = bytes else { return Ok(None) };
        let Ok(raw) = decompress_to_vec(&bytes) else {
            return Ok(None);
        };
        let Ok(v) = squeal_json::parse(&String::from_utf8_lossy(&raw)) else {
            return Ok(None);
        };
        if head(&bytes) != Some(br#"{"v":1,"sources":[],"parts":"#) {
            return Ok(Some(v));
        }
        Ok(self.assemble(db, &v))
    }
    fn assemble(&mut self, db: &Snapshot, v: &Value) -> Option<Value> {
        let paths = v["unread"].as_array()?;
        let mut unread = vec![];
        for p in v["unreadAt"].as_array()? {
            unread.push(paths.get(p.as_i64()? as usize)?.as_js_str()?);
        }
        let mut sources = vec![];
        let mut index = 0i64;
        let mut id = 0i64;
        for pair in v["parts"].as_array()?.chunks(2) {
            index = index.checked_add(pair[0].as_i64()?)?;
            id = id.checked_add(pair.get(1)?.as_i64()?)?;
            if id <= 0 {
                return None;
            }
            let path = paths.get(index as usize)?.as_js_str()?;
            let source = self.parts.entry(id).or_insert_with(|| {
                let bytes = db
                    .connection()
                    .query_row("SELECT part FROM coverage_parts WHERE id=?", [id], |r| {
                        r.get::<_, Vec<u8>>(0)
                    })
                    .ok()?;
                part(&bytes)
            });
            match source.as_ref() {
                Some(s) if s["path"].as_js_str() == Some(path) => sources.push(s.clone()),
                _ => unread.push(path),
            }
        }
        Some(object! {"sources"=>sources,"unread"=>unread})
    }
}
