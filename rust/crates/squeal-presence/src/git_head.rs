//! `HEAD` of a worktree read from its git dir without spawning git (`readGitHead` in
//! `src/core/status/git-head.ts`): a detached `HEAD` is the commit; `ref: <name>` is looked up
//! as a loose ref in the git dir, then in the common dir, then in `packed-refs`, following up to
//! five symbolic refs. Never the index.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use squeal_keys::js::{is_js_whitespace, js_trim};

use crate::paths::{node_join, normalize};

/// Symbolic refs followed before giving up; git itself stops at 5.
const MAX_REF_DEPTH: usize = 5;

/// The commit `HEAD` names; `None` for an unborn `HEAD` or when nothing can be read. A file that
/// exists but cannot be read is an error, as TypeScript throws.
pub fn read_git_head(root: &Path) -> io::Result<Option<String>> {
    let Some(git_dir) = git_dir_of(root)? else {
        return Ok(None);
    };
    let Some(common_dir) = squeal_store::layout::resolve_common_dir(root)? else {
        return Ok(None);
    };
    let mut value = read(&git_dir.join("HEAD"))?;
    for _ in 0..MAX_REF_DEPTH {
        let Some(text) = value else {
            return Ok(None);
        };
        if is_sha(&text) {
            return Ok(Some(text));
        }
        let Some(name) = ref_name(&text) else {
            return Ok(None);
        };
        value = match read(&node_join(&git_dir, &[name]))? {
            Some(loose) => Some(loose),
            None => match read(&node_join(&common_dir, &[name]))? {
                Some(loose) => Some(loose),
                None => packed(&common_dir, name)?,
            },
        };
    }
    Ok(None)
}

/// `/^[0-9a-f]{40}(?:[0-9a-f]{24})?$/`.
fn is_sha(text: &str) -> bool {
    (text.len() == 40 || text.len() == 64)
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `/^ref:\s*(\S+)$/`'s name.
fn ref_name(text: &str) -> Option<&str> {
    let name = text
        .strip_prefix("ref:")?
        .trim_start_matches(is_js_whitespace);
    (!name.is_empty() && !name.contains(is_js_whitespace)).then_some(name)
}

/// The commit `packed-refs` lists for `name`: a line `<sha> <name>`.
fn packed(common_dir: &Path, name: &str) -> io::Result<Option<String>> {
    let text = read(&common_dir.join("packed-refs"))?.unwrap_or_default();
    Ok(text.split('\n').find_map(|line| {
        let mut fields = line.split(' ');
        let sha = fields.next()?;
        (fields.next() == Some(name) && is_sha(sha)).then(|| sha.to_owned())
    }))
}

/// The file's text, trimmed as JavaScript trims; `None` when it is missing, not a directory on
/// the way, or a directory (`isMissing`).
fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(js_trim(&String::from_utf8_lossy(&bytes)).to_owned())),
        Err(e) if is_missing(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

fn is_missing(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::IsADirectory
    )
}

/// `gitDirOf`: `<root>/.git` when it is a directory, else the `gitdir:` its `.git` file names,
/// resolved against `root`. A copy of `squeal_store::layout`'s private reader (row 032-12
/// `NOTES.md`: it moves into `squeal-store` with 032-08).
fn git_dir_of(root: &Path) -> io::Result<Option<PathBuf>> {
    let path = root.join(".git");
    let stat = match fs::symlink_metadata(&path) {
        Ok(stat) => stat,
        Err(e) if is_missing(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    if stat.is_dir() {
        return Ok(Some(path));
    }
    if !stat.is_file() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&fs::read(&path)?).into_owned();
    Ok(gitdir_line(&text).map(|dir| normalize(&root.join(dir))))
}

/// The path of the first `gitdir:` line, trimmed of JavaScript whitespace, as
/// `/^gitdir:\s*(.+?)\s*$/m` captures it.
fn gitdir_line(text: &str) -> Option<&str> {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .filter_map(|line| line.strip_prefix("gitdir:"))
        .map(|rest| rest.trim_matches(is_js_whitespace))
        .find(|dir| !dir.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_shas_and_refs_as_the_patterns_do() {
        assert!(is_sha(&"a".repeat(40)) && is_sha(&"0".repeat(64)));
        assert!(!is_sha(&"A".repeat(40)) && !is_sha(&"a".repeat(41)) && !is_sha(&"g".repeat(40)));
        assert_eq!(ref_name("ref:\trefs/heads/x"), Some("refs/heads/x"));
        assert_eq!(ref_name("ref: a b"), None);
        assert_eq!(ref_name("ref:"), None);
        assert_eq!(ref_name("refs: a"), None);
    }
}
