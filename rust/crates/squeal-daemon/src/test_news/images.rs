//! The decoded checks of the worktrees whose hooks read them, kept over the
//! commits that follow. A run commits about twice a second, less than one
//! whole read takes, so an image also counts when a commit overtook its read:
//! what each commit touched is noted from the first one on (032-571).
use super::{
    FILES,
    budget::CHECKS,
    cache::{Base, Seed},
};
use squeal_store::repos::TestFileRef;
use std::{
    collections::HashMap,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

/// An agent that reads for minutes calls no tool. After this its next hook
/// reads the whole worktree once.
const UNREAD: Duration = Duration::from_secs(300);
/// No tool hook and no Stop lives longer, so none waits longer for a decode.
const WAIT: Duration = Duration::from_millis(1800);

#[derive(Default)]
pub(crate) struct Images(Mutex<HashMap<Arc<str>, Line>>, Condvar);

/// What is known of one worktree. A worktree without a line has had no commit.
#[derive(Default)]
struct Line {
    image: Option<Image>,
    /// Older images are of no use.
    since: u64,
    /// The last commit that touched each file.
    touched: HashMap<TestFileRef, u64>,
    /// The inventories that gave every row a new revision.
    revisions: Vec<(u64, i64)>,
    /// The commit that `decode` reads now. A commit that ends the line ends
    /// the use of it too.
    decoding: Option<u64>,
}

/// From `begin` to the end of a decode, also of one that failed.
pub(super) struct Decoding<'a>(&'a Images, &'a str, u64);
impl Drop for Decoding<'_> {
    fn drop(&mut self) {
        let mut lines = self.0.0.lock().unwrap();
        if let Some(line) = lines.get_mut(self.1).filter(|l| l.decoding == Some(self.2)) {
            line.decoding = None;
        }
        self.0.1.notify_all();
    }
}

struct Image {
    commit: u64,
    base: Arc<Base>,
    read: Instant,
    /// The last read of it did not fit the engine's evidence.
    refuted: bool,
}

impl Line {
    fn end(&mut self, commit: u64) {
        *self = Self {
            since: commit,
            ..Self::default()
        };
    }
}

impl Images {
    /// None beside another, or where a commit has made it worthless.
    pub fn begin<'a>(&'a self, wt: &'a str, commit: u64) -> Option<Decoding<'a>> {
        let mut lines = self.0.lock().unwrap();
        let line = lines.entry(wt.into()).or_default();
        if line.decoding.is_some() || commit < line.since {
            return None;
        }
        line.decoding = Some(commit);
        Some(Decoding(self, wt, commit))
    }

    /// Whether a decode has work and none runs. `more`: also with an image.
    pub fn missing(&self, wt: &str, more: bool) -> bool {
        let lines = self.0.lock().unwrap();
        let none = |l: &Line| l.decoding.is_none() && (more || l.image.is_none());
        lines.get(wt).is_none_or(none)
    }

    /// The image as of `commit`. A file that a later commit touched too is
    /// read again as well: its rows are read from the snapshot either way.
    /// Waits for a decode that it can use: that ends sooner than its own.
    pub fn seed(&self, wt: &str, commit: u64) -> Option<Seed> {
        let coming = |lines: &mut HashMap<_, Line>| {
            let at = lines.get(wt).and_then(|line| line.decoding);
            at.is_some_and(|at| at <= commit)
        };
        let lines = self.0.lock().unwrap();
        let (mut lines, _) = self.1.wait_timeout_while(lines, WAIT, coming).unwrap();
        let line = lines.get_mut(wt)?;
        let image = line.image.as_mut().filter(|i| i.commit <= commit)?;
        image.read = Instant::now();
        let revision = (line.revisions.iter().rev())
            .find(|(at, _)| (image.commit + 1..=commit).contains(at))
            .map_or(image.base.revision, |(_, revision)| Some(*revision));
        Some(Seed {
            base: image.base.clone(),
            dirty: (line.touched.iter())
                .filter(|(_, at)| image.commit < commit && **at > image.commit)
                .map(|(file, _)| file.clone())
                .collect(),
            revision,
        })
    }

    /// A hook read the worktree without the image: its finished read still held.
    pub fn used(&self, wt: &str) {
        if let Some(line) = self.0.lock().unwrap().get_mut(wt)
            && let Some(image) = &mut line.image
        {
            image.read = Instant::now();
        }
    }

    pub fn keep(&self, wt: &str, commit: u64, base: &Arc<Base>) {
        let mut lines = self.0.lock().unwrap();
        let line = lines.entry(wt.into()).or_default();
        if commit < line.since || line.image.as_ref().is_some_and(|i| i.commit > commit) {
            return;
        }
        line.touched.retain(|_, at| *at > commit);
        line.revisions.retain(|(at, _)| *at > commit);
        line.image = Some(Image {
            commit,
            base: base.clone(),
            read: Instant::now(),
            refuted: line.image.as_ref().is_some_and(|i| i.refuted),
        });
        Self::bound(&mut lines, CHECKS);
    }

    /// Whether the projection of the image fits the engine's evidence. Twice
    /// in a row it does not: no race. Then the next read is a whole one.
    pub fn fitted(&self, wt: &str, fits: bool) {
        if let Some(line) = self.0.lock().unwrap().get_mut(wt)
            && let Some(image) = &mut line.image
            && std::mem::replace(&mut image.refuted, !fits)
            && !fits
        {
            line.image = None;
        }
    }

    pub fn touch(
        &self,
        wt: &Arc<str>,
        commit: u64,
        files: Vec<TestFileRef>,
        revision: Option<i64>,
    ) {
        let mut lines = self.0.lock().unwrap();
        Self::bound(&mut lines, CHECKS);
        if files.is_empty() && revision.is_none() {
            return;
        }
        let line = lines.entry(wt.clone()).or_default();
        line.touched
            .extend(files.into_iter().map(|file| (file, commit)));
        line.revisions
            .extend(revision.map(|revision| (commit, revision)));
        if line.touched.len() > FILES || line.revisions.len() > 64 {
            line.end(commit);
        }
    }

    pub fn end(&self, wt: &Arc<str>, commit: u64) {
        self.0
            .lock()
            .unwrap()
            .entry(wt.clone())
            .or_default()
            .end(commit);
        self.1.notify_all();
    }

    pub fn warm(&self) -> bool {
        self.0
            .lock()
            .unwrap()
            .values()
            .any(|line| line.image.is_some())
    }

    /// One worktree of any size, and more while all fit in the checks that
    /// one worktree may have. The one read last stays.
    fn bound(lines: &mut HashMap<Arc<str>, Line>, most: usize) {
        let mut images: Vec<_> = (lines.values_mut())
            .filter(|line| line.image.is_some())
            .collect();
        images.sort_by_key(|line| std::cmp::Reverse(line.image.as_ref().unwrap().read));
        let mut checks = 0;
        for (i, line) in images.into_iter().enumerate() {
            let image = line.image.as_ref().unwrap();
            checks += image.base.records.len();
            if image.read.elapsed() > UNREAD || (i > 0 && checks > most) {
                line.image = None;
            }
        }
    }
}

#[test]
fn images_of_several_worktrees_are_bounded_by_checks_and_age() {
    let (_tmp, _s, _writers, mut db, pin, _) = super::parity::fixture();
    let tx = db.transaction().unwrap();
    let images = Images::default();
    for (wt, checks) in [("a", 3), ("b", 9), ("c", 2)] {
        let base = Base::sized(&tx, &pin, checks).unwrap();
        images.keep(wt, 1, &Arc::new(base));
    }
    let left = |most| {
        let mut lines = images.0.lock().unwrap();
        Images::bound(&mut lines, most);
        let mut left: Vec<_> = (lines.iter().filter(|(_, l)| l.image.is_some()))
            .map(|(wt, _)| wt.to_string())
            .collect();
        left.sort();
        left.concat()
    };
    assert_eq!(left(14), "abc");
    // The oldest read goes first. One alone may be of any size.
    assert_eq!(left(13), "bc");
    assert!(images.seed("b", 1).is_some());
    assert_eq!(left(1), "b");
    let mut lines = images.0.lock().unwrap();
    lines.get_mut("b").unwrap().image.as_mut().unwrap().read -= UNREAD;
    drop(lines);
    assert_eq!(left(14), "");
    assert!(!images.warm());
}

#[test]
fn an_image_that_does_not_fit_twice_in_a_row_is_dropped() {
    let (_tmp, _s, _writers, mut db, pin, _) = super::parity::fixture();
    let tx = db.transaction().unwrap();
    let images = Images::default();
    images.keep("w", 1, &Arc::new(Base::sized(&tx, &pin, 1).unwrap()));
    for (fits, kept) in [(false, true), (true, true), (false, true), (false, false)] {
        images.fitted("w", fits);
        assert_eq!(images.seed("w", 1).is_some(), kept);
    }
}

#[test]
fn a_read_takes_the_decode_that_runs_and_not_a_worthless_one() {
    let (_tmp, _s, _writers, mut db, pin, _) = super::parity::fixture();
    let base = Arc::new(Base::sized(&db.transaction().unwrap(), &pin, 1).unwrap());
    // Kept, ended by a commit of the same files, failed, and a panic.
    for case in 0..4 {
        let images = Images::default();
        let decoding = images.begin("w", 5).unwrap();
        assert!(images.begin("w", 6).is_none(), "one at a time");
        assert!(images.seed("w", 4).is_none(), "of an older snapshot");
        std::thread::scope(|scope| {
            let read = scope.spawn(|| images.seed("w", 7).is_some());
            let end = Instant::now() + Duration::from_millis(50);
            while Instant::now() < end {
                assert!(!read.is_finished(), "it did not wait");
                std::thread::yield_now();
            }
            match case {
                0 => images.keep("w", 5, &base),
                1 => images.end(&"w".into(), 6),
                _ => {}
            }
            if case == 1 {
                assert!(!read.join().unwrap(), "it goes on at once");
                images.keep("w", 5, &base);
                assert!(images.missing("w", false));
                drop(decoding);
            } else {
                let end = scope.spawn(move || {
                    let _decoding = decoding;
                    assert!(case != 3, "on purpose");
                });
                assert_eq!(end.join().is_err(), case == 3);
                assert_eq!(read.join().unwrap(), case == 0);
            }
        });
        assert_eq!(images.missing("w", false), case != 0);
    }
}
