//! Git pathspecs are bounded in aggregate. A fallback must match the same literal bytes.

use squeal_json::JsString;
use std::borrow::Cow;
use std::collections::HashSet;

/// Maximum UTF-8 argument bytes, including one separator per path.
pub const COMMAND_LINE_PATH_BYTES: usize = 16 * 1024;
/// Bound Git's per-index-entry pathspec matching work too.
pub const PATHSPEC_LIMIT_PATHS: usize = 100;

/// Whether all paths together fit the command line's path budget.
pub fn fits_command_line(paths: &[&str]) -> bool {
    let mut left = COMMAND_LINE_PATH_BYTES;
    for path in paths {
        if path.len() >= left {
            return false;
        }
        left -= path.len() + 1;
    }
    true
}

/// Whether Git can be asked for these literal paths rather than the whole tree.
pub fn fits_pathspecs(paths: &[&str]) -> bool {
    paths.len() <= PATHSPEC_LIMIT_PATHS && fits_command_line(paths)
}

/// The exact bytes of an observed JS path. A lone surrogate names no file.
pub fn byte_name(path: &JsString) -> Option<&[u8]> {
    path.as_str().map(str::as_bytes)
}

/// Split `-z` output, dropping only the empty field after a final NUL.
pub fn byte_names(output: &[u8]) -> Vec<&[u8]> {
    if output.is_empty() {
        return Vec::new();
    }
    output
        .strip_suffix(&[0])
        .unwrap_or(output)
        .split(|b| *b == 0)
        .collect()
}

/// Decode as Node does for display, never for comparing filenames.
pub fn decoded_name(name: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(name)
}

/// A UTF-8 path only if encoding it again gives exactly this Git name.
pub fn text_name(name: &[u8]) -> Option<&str> {
    str::from_utf8(name).ok()
}

/// Literal Git directory matches, including the directory itself, in input order.
pub fn names_below<'a>(names: &[&'a [u8]], directories: &HashSet<&[u8]>) -> Vec<&'a [u8]> {
    names
        .iter()
        .copied()
        .filter(|name| below(name, directories))
        .collect()
}

pub(super) fn below(name: &[u8], directories: &HashSet<&[u8]>) -> bool {
    directories.contains(b".".as_slice())
        || directories.contains(name)
        || name
            .iter()
            .enumerate()
            .any(|(i, b)| *b == b'/' && directories.contains(&name[..i]))
}
