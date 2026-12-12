//! A fixture tree's entries (`writeEntries`, `test/contracts/ps-source/tree.ts`), decoded in full
//! before anything is written (review wave-3c B4): every failure names the entry's path in the
//! line, such as `input.second.tree[0].type`.

use std::fs;
use std::path::Path;

use squeal_json::Value;

/// What an entry makes.
pub enum Kind {
    Dir,
    File(Vec<u8>),
    Link(Vec<u8>),
}

/// One entry: its path under the root, what it makes and its mode (set after every entry is
/// written, deepest first).
pub struct Entry {
    pub path: String,
    pub kind: Kind,
    pub mode: Option<u32>,
}

const KEYS: [&str; 6] = ["path", "type", "text", "hex", "target", "mode"];

fn text(v: &Value, at: &str) -> String {
    match v {
        Value::String(s) => s
            .as_str()
            .unwrap_or_else(|| panic!("{at}: text with a lone surrogate: {s:?}"))
            .to_owned(),
        other => panic!("{at}: not text: {other:?}"),
    }
}

fn hex(v: &Value, at: &str) -> Vec<u8> {
    let digits = text(v, at);
    let well_formed =
        digits.len().is_multiple_of(2) && digits.bytes().all(|b| b.is_ascii_hexdigit());
    assert!(well_formed, "{at}: not hex: {digits:?}");
    (0..digits.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap())
        .collect()
}

/// One entry at `at`.
pub fn entry(v: &Value, at: &str) -> Entry {
    let Value::Object(e) = v else {
        panic!("{at}: not an object: {v:?}")
    };
    for (key, _) in e.iter() {
        let known = key.as_str().is_some_and(|k| KEYS.contains(&k));
        assert!(known, "{at}.{}: not an entry field", key.to_string_lossy());
    }
    let required = |key: &str| e.get(key).unwrap_or_else(|| panic!("{at}.{key}: missing"));
    let path = text(required("path"), &format!("{at}.path"));
    let kind = text(required("type"), &format!("{at}.type"));
    // Exactly one of `hex` and `key` (`text` or `target`).
    let bytes = |key: &str| match (e.get("hex"), e.get(key)) {
        (Some(h), None) => hex(h, &format!("{at}.hex")),
        (None, Some(t)) => text(t, &format!("{at}.{key}")).into_bytes(),
        _ => panic!("{at}: needs exactly one of hex and {key}"),
    };
    let none_of = |keys: &[&str]| {
        for key in keys {
            assert!(e.get(key).is_none(), "{at}.{key}: not a {kind}'s field");
        }
    };
    let kind = match kind.as_str() {
        "dir" => {
            none_of(&["text", "hex", "target"]);
            Kind::Dir
        }
        "file" => {
            none_of(&["target"]);
            Kind::File(bytes("text"))
        }
        "link" => {
            // `writeEntries` sets no mode on a link.
            none_of(&["text", "mode"]);
            Kind::Link(bytes("target"))
        }
        other => panic!("{at}.type: not dir, file or link: {other:?}"),
    };
    let mode = e.get("mode").map(|m| match m {
        Value::Int(n) if (0..=0o7777).contains(n) => *n as u32,
        other => panic!("{at}.mode: not a mode: {other:?}"),
    });
    Entry { path, kind, mode }
}

/// The list of entries at `at`.
pub fn entries(v: &Value, at: &str) -> Vec<Entry> {
    let Value::Array(list) = v else {
        panic!("{at}: not a list: {v:?}")
    };
    list.iter()
        .enumerate()
        .map(|(i, e)| entry(e, &format!("{at}[{i}]")))
        .collect()
}

/// `writeEntries`: directories, files and links in order, then the modes, deepest first.
pub fn write(root: &Path, entries: &[Entry]) {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    for e in entries {
        let path = root.join(&e.path);
        match &e.kind {
            Kind::Dir => fs::create_dir_all(&path).unwrap(),
            Kind::File(bytes) => fs::write(&path, bytes).unwrap(),
            Kind::Link(target) => {
                std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(target), &path).unwrap();
            }
        }
    }
    for e in entries.iter().rev() {
        if let Some(mode) = e.mode {
            fs::set_permissions(root.join(&e.path), fs::Permissions::from_mode(mode)).unwrap();
        }
    }
}
