//! File and listing hashes (`hash/blob.ts`, `keys/observed.ts`) and the ids
//! of a worktree and a clone (`fs/git-layout.ts`, `store-process/paths.ts`).

use crate::digest::{hex, sha1_hex, sha256};
use crate::js::sort_utf16;
use sha1::{Digest, Sha1};
use sha2::Sha256;

/// A repository's git object format, `extensions.objectFormat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFormat {
    Sha1,
    Sha256,
}

/// The git blob id of `bytes`: `sha1("blob <len>\0" + bytes)`, sha256 in an
/// `objectFormat=sha256` repository. No git filter applies; a symlink hashes
/// its target path's bytes.
pub fn blob_hash(bytes: &[u8], format: ObjectFormat) -> String {
    let head = format!("blob {}\0", bytes.len());
    match format {
        ObjectFormat::Sha1 => hex(&Sha1::new()
            .chain_update(head)
            .chain_update(bytes)
            .finalize()),
        ObjectFormat::Sha256 => hex(&Sha256::new()
            .chain_update(head)
            .chain_update(bytes)
            .finalize()),
    }
}

/// A listing's hash: sha1 of the entry names in UTF-16 order, joined by NUL;
/// sha1 in a sha256 repository too.
pub fn names_hash<S: AsRef<str>>(names: &[S]) -> String {
    let mut sorted: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    sort_utf16(&mut sorted);
    sha1_hex(&[sorted.join("\0").as_bytes()])
}

/// The hash of a listing whose directory is absent: `sha1("\0absent")`.
pub const ABSENT_LISTING: &str = "67c81d0318898a2410949fe89838771236642c28";

/// The hash of a listing with no entry: `sha1("\0empty")`.
pub const EMPTY_LISTING: &str = "e4b13d3f0131de6ef77366cf38d975cb5b26d2d9";

/// What the worktree's own `.git` is, read by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitEntry {
    Directory,
    /// Anything else that exists: a linked worktree's `gitdir:` file.
    File,
}

/// The path whose hash is its kind, not its bytes (`GIT_ENTRY`).
pub const GIT_ENTRY_PATH: &str = ".git";

/// The `.git` entry's hash by its kind (`gitEntryByKind`): `sha1(".git directory")`
/// or `sha1(".git file")`, `None` when absent. Its bytes name the worktree,
/// which no key holds.
pub fn git_entry_hash(entry: Option<GitEntry>) -> Option<String> {
    let kind = match entry? {
        GitEntry::Directory => "directory",
        GitEntry::File => "file",
    };
    Some(sha1_hex(&[format!(".git {kind}").as_bytes()]))
}

/// A worktree's id: the first 16 hex characters of sha256 over its real path.
pub fn worktree_id(real_path: &str) -> String {
    first_16_of_sha256(real_path)
}

/// A clone's id: the first 16 hex characters of sha256 over its git common dir.
pub fn clone_id(common_dir: &str) -> String {
    first_16_of_sha256(common_dir)
}

fn first_16_of_sha256(text: &str) -> String {
    hex(&sha256(&[text.as_bytes()])[..8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_markers_are_their_hashes() {
        assert_eq!(ABSENT_LISTING, sha1_hex(&[b"\0absent"]));
        assert_eq!(EMPTY_LISTING, sha1_hex(&[b"\0empty"]));
    }

    #[test]
    fn git_entry_absent_is_none() {
        assert_eq!(git_entry_hash(None), None);
        assert_ne!(
            git_entry_hash(Some(GitEntry::File)),
            git_entry_hash(Some(GitEntry::Directory))
        );
    }
}
