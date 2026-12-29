//! Which results the worktrees of this clone stored last (032-1085). In memory
//! only: a listing reads the store itself, so nothing here is a proof, and who
//! missed something is told that it did.
use squeal_store::repos::TestFileRef;
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// Files that are kept, about 1 MB. A worktree looks after each write.
const KEPT: usize = 4096;

pub(crate) struct Post {
    pub root: Arc<str>,
    /// With the key that each result was stored at.
    pub files: Vec<(TestFileRef, String)>,
    /// That worktree has more to run.
    pub more: bool,
    /// Some: these are claims starting or ending, not results.
    pub started: Option<bool>,
}

#[derive(Default)]
pub(crate) struct Board {
    /// How many posts there were.
    count: AtomicU64,
    pub imports: Arc<AtomicU64>,
    posts: Mutex<History>,
}

#[derive(Default)]
struct History {
    queue: VecDeque<Arc<Post>>,
    kept: usize,
}

impl Board {
    pub fn post(&self, root: &Arc<str>, files: Vec<(TestFileRef, String)>, more: bool) {
        self.announce(root, files, more, None)
    }

    pub fn announce(
        &self,
        root: &Arc<str>,
        files: Vec<(TestFileRef, String)>,
        more: bool,
        started: Option<bool>,
    ) {
        if files.is_empty() {
            return;
        }
        let root = root.clone();
        let mut posts = self.posts.lock().unwrap();
        posts.kept += files.len();
        posts.queue.push_back(Arc::new(Post {
            root,
            files,
            more,
            started,
        }));
        while posts.kept > KEPT && posts.queue.len() > 1 {
            posts.kept -= posts.queue.pop_front().unwrap().files.len();
        }
        self.count.fetch_add(1, Ordering::Release);
    }

    pub fn count(&self) -> u64 {
        self.count.load(Ordering::Acquire)
    }

    /// The posts after the first `seen`, and how many there are now. None for
    /// the posts: some of them are gone.
    pub fn since(&self, seen: u64) -> (Option<Vec<Arc<Post>>>, u64) {
        let posts = self.posts.lock().unwrap();
        let count = self.count();
        let new = count.saturating_sub(seen) as usize;
        let first = posts.queue.len().checked_sub(new);
        (
            first.map(|n| posts.queue.range(n..).cloned().collect()),
            count,
        )
    }
}

#[test]
fn each_reader_gets_what_is_new_or_that_it_missed_some() {
    let board = Board::default();
    let post = |root: &str, n: usize| {
        let file = |i| (TestFileRef::new("app", format!("{i}.test.mjs")), "k".into());
        board.post(&root.into(), (0..n).map(file).collect(), false);
    };
    let read = |seen| {
        let (posts, count) = board.since(seen);
        let roots = |p: Vec<Arc<Post>>| p.iter().map(|p| p.root.to_string()).collect::<Vec<_>>();
        (posts.map(roots), count)
    };
    assert_eq!(read(0), (Some(vec![]), 0));
    post("a", 1);
    post("nothing", 0);
    post("b", 2);
    assert_eq!(read(0), (Some(vec!["a".into(), "b".into()]), 2));
    assert_eq!(read(1), (Some(vec!["b".into()]), 2));
    assert_eq!(read(2), (Some(vec![]), 2));
    post("c", KEPT - 1);
    assert_eq!(read(1), (None, 3), "b is gone");
    assert_eq!(read(2), (Some(vec!["c".into()]), 3));
    // The newest stays, however large it is.
    post("d", KEPT + 1);
    assert_eq!(read(3), (Some(vec!["d".into()]), 4));
}
