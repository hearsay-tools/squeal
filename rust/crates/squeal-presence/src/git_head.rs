//! `HEAD` of a worktree read from its git dir without spawning git (`readGitHead` in
//! `src/core/status/git-head.ts`): a detached `HEAD` is the commit; `ref: <name>` is looked up
//! as a loose ref in the git dir, then in the common dir, then in `packed-refs`, following up to
//! five symbolic refs. Never the index.

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use squeal_keys::js::{is_js_whitespace, js_trim};

use squeal_store::layout::{git_dir_of, is_missing};

use crate::paths::node_join;

/// Symbolic refs followed before giving up; git itself stops at 5.
const MAX_REF_DEPTH: usize = 5;

/// A file read that failed, with what Node's error names beside the errno: the syscall and the
/// path. It rides inside the `io::Error` [`read_git_head`] returns, of the same kind, so status
/// can word the error as `readFileSync` throws it (review wave 2d B1).
#[derive(Debug)]
pub struct FsCall {
    pub syscall: &'static str,
    pub path: PathBuf,
    pub source: io::Error,
}

impl fmt::Display for FsCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}: {}",
            self.syscall,
            self.path.display(),
            self.source
        )
    }
}

impl Error for FsCall {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// The commit `HEAD` names; `None` for an unborn `HEAD` or when nothing can be read. A file that
/// exists but cannot be read is an error, as TypeScript throws; a ref file's carries an
/// [`FsCall`].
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
        Err(source) => Err(io::Error::new(
            source.kind(),
            FsCall {
                syscall: "open",
                path: path.to_owned(),
                source,
            },
        )),
    }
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
