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
    let mut blob = BlobHasher::new(bytes.len() as u64, format);
    blob.update(bytes);
    blob.finish().expect("the entire slice was supplied")
}

/// The same git object framing for callers that supply the content in chunks.
pub struct BlobHasher {
    digest: BlobDigest,
    remaining: Option<u64>,
}

enum BlobDigest {
    Sha1(Sha1),
    Sha256(Sha256),
}

impl BlobHasher {
    pub fn new(size: u64, format: ObjectFormat) -> Self {
        let head = format!("blob {size}\0");
        let digest = match format {
            ObjectFormat::Sha1 => BlobDigest::Sha1(Sha1::new().chain_update(head)),
            ObjectFormat::Sha256 => BlobDigest::Sha256(Sha256::new().chain_update(head)),
        };
        Self {
            digest,
            remaining: Some(size),
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.remaining = self
            .remaining
            .and_then(|n| n.checked_sub(bytes.len() as u64));
        match &mut self.digest {
            BlobDigest::Sha1(hash) => hash.update(bytes),
            BlobDigest::Sha256(hash) => hash.update(bytes),
        }
    }

    /// Never return a hash of content that disagrees with its length header.
    pub fn finish(self) -> Option<String> {
        if self.remaining != Some(0) {
            return None;
        }
        Some(match self.digest {
            BlobDigest::Sha1(hash) => hex(&hash.finalize()),
            BlobDigest::Sha256(hash) => hex(&hash.finalize()),
        })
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

/// The path that stands for what `HEAD` says, wherever the worktree has it.
pub const GIT_HEAD_PATH: &str = ".git/HEAD";

/// Its hash. `pointer` is the text of a `.git` that is a file, which names the
/// worktree: a run that looked into `.git` may rest on it too (032-1021).
pub fn git_head_hash(pointer: &str, head: &str) -> String {
    sha1_hex(&[format!(".git HEAD {head}\0{pointer}").as_bytes()])
}

/// The path that stands for the settings of the repository: its `config`, and
/// that it has none of the files beside it.
pub const GIT_CONFIG_PATH: &str = ".git/config";

/// No file: the path that stands for the commit of the branch in `HEAD`, for a
/// run that read the branch's ref file.
pub const GIT_COMMIT_PATH: &str = ".git/HEAD^{commit}";

/// Inputs in `.git`. None is a file that the ledger holds.
pub const IN_GIT: [&str; 3] = [GIT_HEAD_PATH, GIT_CONFIG_PATH, GIT_COMMIT_PATH];

pub fn git_config_hash(config: &str) -> String {
    sha1_hex(&[format!(".git config {config}").as_bytes()])
}

/// `loose`: the branch has a ref file, not only a line in `packed-refs`.
pub fn git_commit_hash(commit: &str, loose: bool) -> String {
    sha1_hex(&[format!(".git commit {commit} {loose}").as_bytes()])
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
    fn streamed_blobs_agree_at_every_split_and_check_the_length() {
        let data = (0..=255).collect::<Vec<u8>>();
        for format in [ObjectFormat::Sha1, ObjectFormat::Sha256] {
            for bytes in [&[][..], &data[..]] {
                let expected = blob_hash(bytes, format);
                for split in 0..=bytes.len() {
                    let mut blob = BlobHasher::new(bytes.len() as u64, format);
                    blob.update(&bytes[..split]);
                    blob.update(&bytes[split..]);
                    assert_eq!(blob.finish().as_deref(), Some(expected.as_str()));
                }
            }
            assert!(BlobHasher::new(1, format).finish().is_none());
            let mut long = BlobHasher::new(1, format);
            long.update(b"ab");
            assert!(long.finish().is_none());
        }
    }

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
