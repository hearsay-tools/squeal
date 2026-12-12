//! `checkout/commit-identity.ts` (review wave-22 B1, spec 023 D4.2, D7.1, D7.2): what makes a
//! folder a commit worktree Squeal made, which `squeal ps` asks before it offers `squeal stop
//! --at` for one. It reads the tree, its `.git` file and the worktree's admin folder; it writes
//! nothing.
//!
//! A marker's common dir is a JavaScript string that may hold a lone surrogate, so the `path`
//! functions run over it through [`JsPath`]; the paths read from the filesystem are `String`s.

use std::fs;
use std::path::Path;

use squeal_json::JsString;
use squeal_store::layout::worktree_id_of_real_path;

use super::git_checkouts_dir;
use super::marker::{CheckoutMarker, read_marker};
use crate::js::pattern;
use crate::model::path::{basename, is_absolute, join, normalize};

/// `IDENTITY_FAILED`: why Squeal keeps a commit worktree's folder whose tree fails the check.
pub const IDENTITY_FAILED: &str =
    "its tree is not a commit worktree Squeal made; check it and remove it by hand";

/// A JavaScript string's code units as Rust text, for the `path` functions, which look only at
/// `/` and `.`: each surrogate unit, paired or lone, is one character of the private-use range
/// U+FD800..U+FDFFF, every other unit its own character. [`JsPath::text`] undoes it exactly.
pub struct JsPath(String);

impl JsPath {
    pub fn new(js: &JsString) -> Self {
        let char_of = |u: u16| {
            let n = u32::from(u);
            let n = if (0xD800..0xE000).contains(&n) {
                0xF_0000 + n
            } else {
                n
            };
            char::from_u32(n).expect("a BMP scalar or a private-use one")
        };
        Self(js.units().map(char_of).collect())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The JavaScript string of `text`, built of [`JsPath`] characters.
    pub fn text(text: &str) -> JsString {
        let unit_of = |c: char| {
            let n = c as u32;
            let n = if (0xF_D800..0xF_E000).contains(&n) {
                n - 0xF_0000
            } else {
                n
            };
            u16::try_from(n).expect("a JsPath character")
        };
        JsString::from_utf16(text.chars().map(unit_of).collect())
    }
}

/// `path.dirname`: [`crate::model::path::dirname`].
pub use crate::model::path::dirname as node_dirname;

/// `path.resolve(base, path)` for an absolute `base`: the joined path normalized, its trailing
/// slashes dropped but the root's.
fn resolve(base: &str, path: &str) -> String {
    let joined = if is_absolute(path) {
        normalize(path)
    } else {
        join(&[base, path])
    };
    let trimmed = joined.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// `fs.realpathSync(path)`: Node's own implementation resolves the path first (`..` taken
/// lexically, trailing slashes dropped), then follows the links. `None` where it throws.
fn realpath(path: &str) -> Option<String> {
    let resolved = if is_absolute(path) {
        resolve("/", path)
    } else {
        normalize(path)
    };
    let real = fs::canonicalize(Path::new(&resolved)).ok()?;
    Some(real.to_string_lossy().into_owned())
}

/// `readFileSync(path, "utf8")`; `None` where it throws.
fn read_text(path: &str) -> Option<String> {
    fs::read(path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// `lstatOrNull(path)?.isDirectory() === true` (`isFile` with `file`); an `lstat` error other
/// than a missing path throws in TypeScript, which `commitIdentity` turns into `null`: both are
/// `false` here.
fn lstat_is(path: &str, file: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| if file { m.is_file() } else { m.is_dir() })
}

/// `commitFolderName`: the folder name of the commit worktree at `commit` for `fingerprint`.
pub fn commit_folder_name(commit: &JsString, fingerprint: &JsString) -> JsString {
    let mut name = JsString::from("commit-");
    name.push_js(commit);
    name.push_str("-");
    name.push_js(fingerprint);
    name
}

/// `CommitIdentity`: a commit worktree that passed the identity check; real paths.
#[derive(Debug, Clone, PartialEq)]
pub struct CommitIdentity {
    pub tree: String,
    pub folder: String,
    pub marker: CheckoutMarker,
}

/// `commitIdentity`: the identity of the commit worktree at `tree`, or `None` when it is not one
/// Squeal made (or a read throws).
pub fn commit_identity(given: &str) -> Option<CommitIdentity> {
    if basename(given) != "tree" || !lstat_is(given, false) {
        return None;
    }
    let tree = realpath(given)?;
    let folder = node_dirname(&tree).to_owned();
    let marker = read_marker(&folder)?;
    let fingerprint = marker.fingerprint.as_ref()?;
    if commit_folder_name(&marker.commit, fingerprint) != basename(&folder) {
        return None;
    }
    if !is_checkout_location(node_dirname(&folder), &marker.common_dir) {
        return None;
    }
    if !is_squeals(&tree, &marker.common_dir)? {
        return None;
    }
    Some(CommitIdentity {
        tree,
        folder,
        marker,
    })
}

/// `isCheckoutLocation`: the git folder's checkouts dir, or a cache dir named for the
/// repository (its worktree id, the SHA-256 of the common dir's UTF-8, U+FFFD for a lone
/// surrogate, as Node hashes it).
pub fn is_checkout_location(dir: &str, common_dir: &JsString) -> bool {
    git_checkouts_dir(common_dir) == dir
        || basename(dir) == worktree_id_of_real_path(&common_dir.to_string_lossy())
}

/// `isSqueals`: the tree is a linked worktree of `common_dir` that names it back, locked by
/// Squeal. `None` where a read throws.
fn is_squeals(tree: &str, common_dir: &JsString) -> Option<bool> {
    let dot_git = join(&[tree, ".git"]);
    if !lstat_is(&dot_git, true) {
        return Some(false);
    }
    // `/^gitdir: (.+)$/m`, then `trim`.
    let gitdir = pattern("{BOL}gitdir: ({DOT}+){EOL}");
    let text = read_text(&dot_git)?;
    let Some(found) = gitdir.captures(&text).ok().flatten() else {
        return Some(false);
    };
    let line = squeal_keys::js::js_trim(found.get(1).map_or("", |m| m.as_str()));
    let admin = realpath(&if is_absolute(line) {
        line.to_owned()
    } else {
        resolve(tree, line)
    })?;
    let worktrees = JsPath::text(&join(&[JsPath::new(common_dir).as_str(), "worktrees"]));
    if worktrees != node_dirname(&admin) {
        return Some(false);
    }
    let back_text = read_text(&join(&[&admin, "gitdir"]))?;
    let back = squeal_keys::js::js_trim(&back_text);
    let back = realpath(&if is_absolute(back) {
        back.to_owned()
    } else {
        resolve(&admin, back)
    })?;
    if back != realpath(&dot_git)? {
        return Some(false);
    }
    let locked = read_text(&join(&[&admin, "locked"]))?;
    Some(squeal_keys::js::js_trim(&locked) == "squeal")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_dirname_is_nodes() {
        for (path, want) in [
            ("", "."),
            ("/", "/"),
            ("//", "/"),
            ("//a", "//"),
            ("/a", "/"),
            ("a", "."),
            ("a/", "."),
            ("/a/b", "/a"),
            ("/a/b/", "/a"),
            ("/a//b", "/a/"),
            ("a//b//", "a/"),
            ("///a", "//"),
        ] {
            assert_eq!(node_dirname(path), want, "{path:?}");
        }
    }

    #[test]
    fn js_path_keeps_every_unit() {
        let units = vec![0x2F, 0xD800, 0x2F, 0xD83D, 0xDE00, 0xDC00, 0x41, 0xFFFF];
        let js = JsString::from_utf16(units.clone());
        let back: Vec<u16> = JsPath::text(JsPath::new(&js).as_str()).units().collect();
        assert_eq!(back, units);
        let astral = JsString::from("/\u{FD900}/x");
        assert_eq!(JsPath::text(JsPath::new(&astral).as_str()), astral);
    }
}
