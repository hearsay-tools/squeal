//! Beside the walks one file for each worktree: the marks of those that it has
//! made itself (032-1413). A mark is a digest of the walk and of all that the
//! walk was made from, so one that is out of date only says nothing.
use super::{WRITES, Walks};
use squeal_engine::assembly::WalkMark;
use squeal_keys::digest::{hex, sha256};
use std::{
    collections::HashSet,
    fs, io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

const KIND: &str = "marks";
const FORMAT: &[u8] = b"squeal walk marks 1\n";
/// Of each worktree: 1 MB. The states that its branches switch between.
const PER_WORKTREE: usize = 1 << 15;
const WORKTREES: usize = 256;

fn of(walks: &Walks, root: &Path) -> PathBuf {
    let name = hex(&sha256(&[root.as_os_str().as_bytes()]));
    walks.folder.join(format!("{name}.{KIND}"))
}

pub(super) fn read(walks: &Walks, root: &Path) -> HashSet<WalkMark> {
    let bytes = fs::read(of(walks, root)).unwrap_or_default();
    all(&bytes).unwrap_or_default().iter().copied().collect()
}

pub(super) fn write(walks: &Walks, root: &Path, new: &[WalkMark]) -> io::Result<()> {
    if new.is_empty() {
        return Ok(());
    }
    walks.create()?;
    let _one = WRITES.lock().unwrap();
    let path = of(walks, root);
    let old = fs::read(&path).unwrap_or_default();
    let old = all(&old).unwrap_or_default();
    let mut had = HashSet::new();
    let mut bytes = FORMAT.to_vec();
    for mark in new.iter().chain(old) {
        if had.len() < PER_WORKTREE && had.insert(mark) {
            bytes.extend_from_slice(mark);
        }
    }
    let end = sha256(&[&bytes]);
    bytes.extend_from_slice(&end);
    walks.replace(&path, &bytes)?;
    walks.prune(KIND, WORKTREES)
}

/// The newest first. None: not a whole file of this version.
fn all(bytes: &[u8]) -> Option<&[WalkMark]> {
    let (body, end) = bytes.split_last_chunk::<32>()?;
    if sha256(&[body]) != *end {
        return None;
    }
    let (marks, rest) = body.strip_prefix(FORMAT)?.as_chunks();
    rest.is_empty().then_some(marks)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{read, walk, walks};
    use super::*;
    use squeal_engine::assembly::WalkStore;

    /// Each worktree has its own, and the walks are not counted by them.
    #[test]
    fn marks_come_back_for_their_worktree_the_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        let (a, b) = (Path::new("/a"), Path::new("/b"));
        assert_eq!(store.marks(a), HashSet::new());
        store.mark(a, &[]).unwrap();
        assert!(!store.folder.exists());
        store.mark(a, &[[1; 32], [2; 32]]).unwrap();
        assert!(store.is_empty(), "no walks");
        store.mark(b, &[[3; 32]]).unwrap();
        store.mark(a, &[[4; 32], [1; 32]]).unwrap();
        assert_eq!(store.marks(b), HashSet::from([[3; 32]]));
        let had = HashSet::from([[1; 32], [2; 32], [4; 32]]);
        assert_eq!(store.marks(a), had);
        let bytes = fs::read(of(&store, a)).unwrap();
        assert_eq!(all(&bytes).unwrap(), [[4; 32], [1; 32], [2; 32]]);
        // A walk that is stored leaves them, and they leave the walks.
        store
            .write(&[([1; 32], [7; 32], walk("a.ts", &["a.ts"]))])
            .unwrap();
        assert!(!store.is_empty());
        store.mark(b, &[[5; 32]]).unwrap();
        assert_eq!(store.marks(a), had);
        assert_eq!(read(&store, 1, "a.ts").len(), 1);
    }

    #[test]
    fn only_so_many_marks_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        let many = |from: usize| -> Vec<WalkMark> {
            let all = from..from + PER_WORKTREE;
            all.map(|n| sha256(&[&n.to_le_bytes()])).collect()
        };
        let (old, new) = (many(0), many(PER_WORKTREE));
        let root = Path::new("/a");
        store.mark(root, &old).unwrap();
        store.mark(root, &new[1..]).unwrap();
        let kept = store.marks(root);
        assert_eq!(kept.len(), PER_WORKTREE);
        assert!(new[1..].iter().all(|mark| kept.contains(mark)));
        assert!(kept.contains(&old[0]));
    }

    #[test]
    fn marks_with_one_wrong_byte_are_none() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        let root = Path::new("/a");
        store.mark(root, &[[1; 32], [2; 32]]).unwrap();
        let path = of(&store, root);
        let good = fs::read(&path).unwrap();
        for at in [0, FORMAT.len() + 40, good.len() - 1] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            fs::write(&path, bad).unwrap();
            assert_eq!(store.marks(root), HashSet::new());
        }
        // Whole, but by the rules of another version, or not a list of marks.
        let whole = |body: &[u8]| {
            fs::write(&path, [body, &sha256(&[body])].concat()).unwrap();
            store.marks(root)
        };
        assert_eq!(whole(&good[..good.len() - 32]).len(), 2);
        let mut old = good[..good.len() - 32].to_vec();
        old[FORMAT.len() - 2] = b'0';
        assert_eq!(whole(&old), HashSet::new());
        assert_eq!(whole(&good[..good.len() - 33]), HashSet::new());
    }
}
