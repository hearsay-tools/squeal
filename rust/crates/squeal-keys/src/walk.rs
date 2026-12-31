//! A stored walk's hash (`store/list-walks.ts`) and the view of what a walk
//! read (`scheduler/walk-view.ts`, row 025-49).

use crate::digest::{base64, sha256};

/// Raised when the view's content changes; an earlier record then matches no view.
pub const VIEW_ENCODING: &str = "squeal-walk-view/7";

/// The hash of a walk as `test_file_imports` stores it, inflated: sha256 in base64.
pub fn walk_hash(serialized: &[u8]) -> String {
    base64(&sha256(&[serialized]))
}

/// How the caller reads one listed path for a view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewRead {
    /// A file's hash (the `.git` entry's by its kind), or a listing path's directory view.
    Hash(String),
    /// No file there, or a directory where the list names a file: written `-`.
    Absent,
    /// A present file not hashed yet, or a listing path with no view: no view at all.
    Unknown,
}

/// The view of `list` (`walkViews`): sha256 in base64 over
/// `VIEW_ENCODING\0environment\0installed\0`, then `path\0hash\n` per listed
/// path in order, `-` for an absent one. `None` when any path reads
/// [`ViewRead::Unknown`]. Reading the stat cache, listings and disk is the caller's.
pub fn walk_view<S: AsRef<str>>(
    environment: &str,
    installed: &str,
    list: &[S],
    mut read: impl FnMut(&str) -> ViewRead,
) -> Option<String> {
    let mut lines = String::new();
    for path in list {
        let path = path.as_ref();
        lines.push_str(&view_line(path, read(path))?);
    }
    view_of_lines(environment, installed, [Some(&*lines)])
}

/// What one listed path adds to a view. `None`: there is no view.
pub fn view_line(path: &str, read: ViewRead) -> Option<String> {
    Some(match read {
        ViewRead::Hash(hash) => format!("{path}\0{hash}\n"),
        ViewRead::Absent => format!("{path}\0-\n"),
        ViewRead::Unknown => return None,
    })
}

/// [`walk_view`] for a caller that keeps the lines: many lists name the same paths.
pub fn view_of_lines<'a>(
    environment: &str,
    installed: &str,
    lines: impl IntoIterator<Item = Option<&'a str>>,
) -> Option<String> {
    let mut view = format!("{VIEW_ENCODING}\0{environment}\0{installed}\0");
    for line in lines {
        view.push_str(line?);
    }
    Some(base64(&sha256(&[view.as_bytes()])))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No vector reaches a file line: each stops at a listing path or has none. This value is
    /// TypeScript's `walkViews` over a root holding a `.git` directory (2026-12-11).
    #[test]
    fn file_lines_as_typescript_hashes_them() {
        let list = ["src/a.ts", "src/missing.ts", "src/unhashed.ts", ".git"];
        let view = walk_view("env", "inst", &list, |path| match path {
            "src/a.ts" => ViewRead::Hash("aaaa".into()),
            ".git" => ViewRead::Hash(
                crate::files::git_entry_hash(Some(crate::files::GitEntry::Directory)).unwrap(),
            ),
            _ => ViewRead::Absent,
        });
        assert_eq!(
            view.as_deref(),
            Some("dfkjYbCsnld11gKU095bRR/8e8J1YedDK1qHuaIhcP4=")
        );
    }

    #[test]
    fn an_absent_path_is_a_dash_and_an_unknown_one_no_view() {
        let absent = walk_view("e", "i", &["a"], |_| ViewRead::Absent);
        let dash = walk_view("e", "i", &["a"], |_| ViewRead::Hash("-".into()));
        assert_eq!(absent, dash);
        assert_eq!(walk_view("e", "i", &["a"], |_| ViewRead::Unknown), None);
    }
}
