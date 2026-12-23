//! The bytes read as `readFileSync(path, "utf8")` and `JSON.parse` take them: UTF-8 with U+FFFD
//! for invalid sequences, then V8's own scanner decides whether the text is JSON and words the
//! message when it is not (`crate::v8_json`, iterative). Valid text is read in place
//! ([`super::apply`]), never as a tree, so no nesting depth is refused.

use std::cell::Cell;
use std::io;
use std::path::Path;

use squeal_json::Value;

use super::apply::{Applied, apply};
use super::cursor::{Cursor, Kind};
use super::read::{disagreement, no_memory};
use crate::file::ConfigFile;

/// What the text gives the loader.
pub(super) enum Source {
    /// Not JSON, or JSON but no object: [`crate::merge::load`]'s problem and the defaults.
    File(ConfigFile),
    /// A JSON object, over the shape.
    Object(Applied),
}

/// The file's `bytes`; an error only when the text cannot be held in memory.
pub(super) fn source(path: &Path, bytes: &[u8]) -> io::Result<Source> {
    let text = String::from_utf8_lossy(bytes);
    // V8's scanner reads UTF-16 code units: two bytes for each unit, freed before the read.
    let mut units: Vec<u16> = Vec::new();
    if units.try_reserve_exact(text.len()).is_err() {
        return Err(no_memory(path, bytes.len() as u64));
    }
    units.extend(text.encode_utf16());
    if let Some(message) = crate::v8_json::parse_error(&units) {
        return Ok(Source::File(ConfigFile::NotJson(message)));
    }
    drop(units);
    // The cursor keeps offsets as `u32`: lossy text of `MAX_BYTES` is at most three times that.
    if u32::try_from(text.len()).is_err() {
        return Err(no_memory(path, bytes.len() as u64));
    }
    let odd = Cell::new(None);
    let cursor = Cursor::new(&text, &odd);
    let at = cursor.space(0);
    let source = match cursor.kind(at) {
        Kind::Object => Source::Object(apply(&cursor, at)),
        // `got an array`: the items are never read.
        Kind::Array => Source::File(ConfigFile::NotObject(Value::Array(Vec::new()))),
        Kind::Scalar => Source::File(ConfigFile::NotObject(cursor.scalar(at))),
    };
    // Never a guessed value: a scalar the scanner accepted and `squeal_json` refused.
    match odd.get() {
        Some(at) => Err(disagreement(path, at)),
        None => Ok(source),
    }
}
