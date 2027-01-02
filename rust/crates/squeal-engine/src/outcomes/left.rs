//! 032-1424. A test that leaves `out/run-<time>` behind, with a new name each time.
//!
//! One run cannot tell such a name from a fixed one, which the next run would find. Two
//! can: the second made another name in the same folder, though what the first one left
//! still stood there, and it did not ask for that one in any way. So what a run leaves says
//! nothing to the next, and the second result counts.
use super::Selection;
use crate::listing::{fold, is_folder};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// A file that leaves more folders than this behind gets no result.
const MOST: usize = 64;

/// What the last run of a file left, in memory only.
pub(super) struct Left {
    key: String,
    /// The last run that had begun by then. One that ran beside it can have made its
    /// name only because the other one was there.
    until: u64,
    tops: BTreeSet<PathBuf>,
}

/// What run `seq` of `s` left. If the run before it, `last`, proves that this says
/// nothing to the next one, `s` has nothing `left`.
pub(super) fn judge(
    last: Option<Left>,
    s: &mut Selection,
    seq: u64,
    begun: Option<u64>,
    root: &Path,
) -> Option<Left> {
    let beside = s.beside.take()?;
    if s.left.is_empty() || s.remote.is_some() || !s.left.values().all(|own| own.made) {
        return None;
    }
    let tops: BTreeSet<_> = s.left.values().map(|own| own.top.clone()).collect();
    if tops.len() > MOST || !tops.iter().all(|top| is_folder(root, top)) {
        return None;
    }
    let unasked = |last: &Left, top: &PathBuf| {
        last.tops.iter().any(|old| {
            old.parent() == top.parent()
                && !beside.contains(&fold(old))
                && !tops.iter().any(|top| fold(top) == fold(old))
                && is_folder(root, old)
        })
    };
    if let Some(last) = last
        && last.key == s.key
        && last.until < seq
        && tops.iter().all(|top| unasked(&last, top))
    {
        s.scratch.extend(s.left.drain().map(|(path, _)| path));
    }
    Some(Left {
        key: s.key.clone(),
        until: begun.unwrap_or(seq).max(seq),
        tops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::Own;
    use squeal_store::repos::TestFileRef;
    use std::{collections::HashSet, fs};

    struct Tree(PathBuf);
    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A run at `key` that made these new and knows the names `beside` them.
    fn run(key: &str, tops: &[&str], beside: Option<&[&str]>) -> Selection {
        let file = TestFileRef {
            project: String::new(),
            path: "a.test.ts".into(),
        };
        let mut s = Selection::new(file, key, vec![]);
        for top in tops {
            let own = Own {
                top: top.into(),
                may_stay: false,
                input: None,
                missed: false,
                asked: false,
                made: true,
            };
            s.left.insert(format!("{top}/f"), own);
        }
        s.beside = beside.map(|names| names.iter().map(PathBuf::from).collect::<HashSet<_>>());
        s
    }

    #[test]
    fn a_second_run_proves_it_only_beside_what_the_first_left() {
        let name = format!("squeal-left-{}", std::process::id());
        let t = Tree(std::env::temp_dir().join(name));
        for dir in ["out/one", "out/two", "out/three", "out/in/one"] {
            fs::create_dir_all(t.0.join(dir)).unwrap();
        }
        let none = Some(&[][..]);
        // The first is run 5. Run `begun` had begun when it ended.
        let saves = |begun: u64, seq: u64, mut second: Selection| {
            let first = &mut run("k", &["out/one"], none);
            let left = judge(None, first, 5, Some(begun), &t.0);
            assert!(!first.left.is_empty());
            judge(left, &mut second, seq, Some(seq), &t.0);
            second.left.is_empty()
        };
        assert!(saves(5, 6, run("k", &["out/two"], none)));
        assert!(saves(5, 6, run("k", &["out/two", "out/three"], none)));
        assert!(saves(5, 6, run("k", &["out/two"], Some(&["out/x"]))));
        // Another key, two runs at once, and the older one that ends last.
        assert!(!saves(5, 6, run("other", &["out/two"], none)));
        assert!(!saves(6, 6, run("k", &["out/two"], none)));
        assert!(!saves(5, 4, run("k", &["out/two"], none)));
        // It asked for that one, or nobody can say. One name twice. Another folder.
        assert!(!saves(5, 6, run("k", &["out/two"], Some(&["out/one"]))));
        assert!(!saves(5, 6, run("k", &["out/two"], None)));
        assert!(!saves(5, 6, run("k", &["out/one"], none)));
        assert!(!saves(5, 6, run("k", &["out/one", "out/two"], none)));
        assert!(!saves(5, 6, run("k", &["out/in/one"], none)));
        assert!(!saves(5, 6, run("k", &["out/two", "out/in/one"], none)));
        // It is gone by now, or was no folder that the run saw itself make.
        assert!(!saves(5, 6, run("k", &["out/gone"], none)));
        let mut other = run("k", &["out/two", "out/three"], none);
        other.left.get_mut("out/three/f").unwrap().made = false;
        assert!(!saves(5, 6, other));
        let mut there = run("k", &["out/two"], none);
        there.remote = Some("m".into());
        assert!(!saves(5, 6, there));
        let many: Vec<_> = (0..=MOST).map(|i| format!("out/m{i}")).collect();
        for dir in &many {
            fs::create_dir(t.0.join(dir)).unwrap();
        }
        let many: Vec<_> = many.iter().map(String::as_str).collect();
        assert!(!saves(5, 6, run("k", &many, none)));
        assert!(saves(5, 6, run("k", &many[1..], none)));
        // What the first one left has gone: nothing shows that it does not matter.
        fs::remove_dir(t.0.join("out/one")).unwrap();
        let last = Left {
            key: "k".into(),
            until: 5,
            tops: [PathBuf::from("out/one")].into(),
        };
        let mut second = run("k", &["out/two"], none);
        assert!(judge(Some(last), &mut second, 6, Some(6), &t.0).is_some());
        assert!(!second.left.is_empty());
    }
}
