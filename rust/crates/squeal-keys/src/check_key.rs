//! The check key of a test file (`keys/check-key.ts`) and its runtime
//! identity (`keys/runtime-files.ts`).

use crate::digest::sha256_hex;
use squeal_json::{Value, object, to_string};

/// Raised when the encoding below changes, so old keys never collide with new ones.
pub const KEY_ENCODING: &str = "squeal-check-key/2";

/// The mark a listing path's segment carries before its hash (row 023-76).
pub const LISTED_ON_DISK: &str = "names on disk ";

/// The tag of a runtime identity.
pub const RUNTIME_IDENTITY: &str = "squeal-runtime-files/1";

/// A test file: its runner project and its path from the worktree root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestFile<'a> {
    pub project: &'a str,
    pub path: &'a str,
}

/// One closure entry as it enters a key: `path\0hash\0`, with
/// [`LISTED_ON_DISK`] before the hash of a listing path (`dir/`, `./`). A
/// path with no file (`None`) enters nothing.
pub fn encode_segment(path: &str, hash: Option<&str>) -> String {
    let Some(hash) = hash else {
        return String::new();
    };
    let mark = if path.ends_with('/') {
        LISTED_ON_DISK
    } else {
        ""
    };
    format!("{path}\0{mark}{hash}\0")
}

/// The key over encoded segments, in closure order: sha256 of
/// `JSON.stringify([KEY_ENCODING, env, project, path, dependencies, runtime?])`,
/// NUL, then the segments. An empty `runtime` is left out of the array.
pub fn key_from_segments<S: AsRef<str>>(
    env_hash: &str,
    test_file: TestFile<'_>,
    segments: &[S],
    dependencies: &str,
    runtime: &str,
) -> String {
    let mut head = vec![
        Value::from(KEY_ENCODING),
        Value::from(env_hash),
        Value::from(test_file.project),
        Value::from(test_file.path),
        Value::from(dependencies),
    ];
    if !runtime.is_empty() {
        head.push(Value::from(runtime));
    }
    let mut joined = String::with_capacity(segments.iter().map(|s| s.as_ref().len()).sum());
    segments.iter().for_each(|s| joined.push_str(s.as_ref()));
    sha256_hex(&[
        to_string(&Value::Array(head)).as_bytes(),
        b"\0",
        joined.as_bytes(),
    ])
}

/// The content key of a test file. `closure` is sorted and unique already
/// (`assembleClosure`); `hash_of` gives each path's file or listing hash,
/// `None` for no file. `dependencies` is the test file's installed-dependency
/// segment, empty when the environment hash holds them.
pub fn check_key<S: AsRef<str>>(
    env_hash: &str,
    test_file: TestFile<'_>,
    closure: &[S],
    mut hash_of: impl FnMut(&str) -> Option<String>,
    dependencies: &str,
) -> String {
    let segments: Vec<String> = closure
        .iter()
        .map(|path| encode_segment(path.as_ref(), hash_of(path.as_ref()).as_deref()))
        .collect();
    key_from_segments(env_hash, test_file, &segments, dependencies, "")
}

/// The runtime files a key names (row 026-106): `""` with none, else
/// `JSON.stringify(["squeal-runtime-files/1", paths])`, with `{missing}` third
/// when a path is missing here.
pub fn runtime_identity<S: AsRef<str>>(paths: &[S], missing: &[S]) -> String {
    if paths.is_empty() {
        return String::new();
    }
    let list = |items: &[S]| Value::from(items.iter().map(AsRef::as_ref).collect::<Vec<&str>>());
    let mut identity = vec![Value::from(RUNTIME_IDENTITY), list(paths)];
    if !missing.is_empty() {
        identity.push(object! { "missing" => list(missing) });
    }
    to_string(&Value::Array(identity))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_mark_listings_and_drop_absent_files() {
        assert_eq!(encode_segment("src/a.ts", Some("h")), "src/a.ts\0h\0");
        assert_eq!(
            encode_segment("data/", Some("h")),
            "data/\0names on disk h\0"
        );
        assert_eq!(encode_segment("src/gone.ts", None), "");
    }

    #[test]
    fn runtime_identity_names_missing_paths_only_when_there_are_some() {
        assert_eq!(runtime_identity::<&str>(&[], &[]), "");
        assert_eq!(
            runtime_identity(&["a"], &[]),
            r#"["squeal-runtime-files/1",["a"]]"#
        );
        assert_eq!(
            runtime_identity(&["a", "b"], &["b"]),
            r#"["squeal-runtime-files/1",["a","b"],{"missing":["b"]}]"#
        );
    }
}
