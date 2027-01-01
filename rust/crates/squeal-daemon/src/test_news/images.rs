//! The decoded checks of the worktrees whose hooks read them, kept over the
//! commits that follow. A run commits about twice a second, less than one
//! whole read takes, so an image also counts when a commit overtook its read:
//! what each commit touched is noted from the first one on (032-571).
use super::{
    FILES,
    cache::{Base, Seed},
};
use crate::consumers::Key;
use squeal_states::counted::Counts;
use squeal_store::repos::TestFileRef;
use std::{
    collections::HashMap,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

/// A copy of 46,000 checks takes 70 to 85 MB, and each worktree with an agent
/// has one. The tool calls of a working agent are seconds apart. After a longer
/// one, or a wait for its human, its next hook reads all checks once (032-1245).
/// A turn that says it has ended lets go of its copy at once (032-706). This time
/// is for one that does not say so, such as an agent that was ended.
const UNREAD: Duration = Duration::from_secs(60);
/// The checks of all copies together, two worktrees of that size: with five
/// agents at work their copies took 350 MB. A larger worktree has its own alone.
pub(super) const TOGETHER: usize = 100_000;
/// No tool hook and no Stop lives longer, so none waits longer for a decode.
const WAIT: Duration = Duration::from_millis(1800);

#[derive(Default)]
pub(crate) struct Images(Mutex<HashMap<Arc<str>, Line>>, Condvar);

/// What is known of one worktree. A worktree without a line has had no commit.
#[derive(Default)]
struct Line {
    image: Option<Image>,
    counts: Option<Counted>,
    /// The checks of the last image, also when it is gone, or those counted
    /// for the next one. None are known before the first count.
    checks: usize,
    /// When a decode ahead of a Stop was for nothing: no other for a minute.
    thrown: Option<Instant>,
    /// Older images and counts are of no use: what came after them may be gone.
    since: u64,
    /// The same of `revisions`, which only an image needs.
    revised: u64,
    /// The last commit that touched each file.
    touched: HashMap<TestFileRef, u64>,
    /// The inventories that gave every row a new revision.
    revisions: Vec<(u64, i64)>,
    /// The commit that `decode` reads now. A commit that ends the line ends
    /// the use of it too.
    decoding: Option<u64>,
}

/// The states of the worktree counted, as of a commit (032-692).
struct Counted {
    commit: u64,
    counts: Arc<Counts>,
    read: Instant,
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
    /// None: every turn that used it has ended.
    read: Option<Instant>,
    /// The sessions in a turn that used it. Their subagents end no turn.
    sessions: Vec<String>,
    /// The last read of it did not fit the engine's evidence.
    refuted: bool,
}

impl Image {
    fn add(&mut self, session: &str) {
        if !self.sessions.iter().any(|s| s == session) {
            self.sessions.push(session.into());
        }
    }
}

impl Line {
    fn end(&mut self, commit: u64) {
        *self = Self {
            since: commit,
            checks: self.checks,
            thrown: self.thrown,
            ..Self::default()
        };
    }

    /// When a hook last read the image, and its size.
    fn image(&self) -> Option<(Option<Instant>, usize)> {
        let image = self.image.as_ref()?;
        Some((image.read, image.base.records.len()))
    }

    /// Whether a hook may still need the image: one read it in the last minute.
    fn used(&self) -> bool {
        let read = self.image.as_ref().and_then(|image| image.read);
        read.is_some_and(|read| read.elapsed() <= UNREAD)
    }

    /// Without what neither the image nor the counts still have to read. A read
    /// of an older snapshot can end after this. It then finds no trace of the
    /// commits that it lacks, so nothing of it is kept.
    fn settle(&mut self) {
        let image = self.image.as_ref().map(|i| i.commit);
        let counts = self.counts.as_ref().map(|c| c.commit);
        if let Some(oldest) = image.into_iter().chain(counts).min() {
            self.touched.retain(|_, at| *at > oldest);
            self.since = self.since.max(oldest);
        }
        if let Some(image) = image {
            self.revisions.retain(|(at, _)| *at > image);
            self.revised = self.revised.max(image);
        }
    }
}

impl Images {
    /// None beside another, or where a commit has made it worthless.
    pub fn begin<'a>(&'a self, wt: &'a str, commit: u64) -> Option<Decoding<'a>> {
        let mut lines = self.0.lock().unwrap();
        let line = lines.entry(wt.into()).or_default();
        if line.decoding.is_some() || commit < line.since.max(line.revised) {
            return None;
        }
        line.decoding = Some(commit);
        Some(Decoding(self, wt, commit))
    }

    /// Whether a decode has work and none runs. `more`: also with an image, or
    /// without the room for one.
    pub fn missing(&self, wt: &str, more: bool) -> bool {
        let lines = self.0.lock().unwrap();
        let line = lines.get(wt);
        line.is_none_or(|l| l.decoding.is_none())
            && (more || line.is_none_or(|l| l.image.is_none()) && Self::free(&lines, wt))
    }

    /// Whether an image decoded ahead of its Stop has room beside those that
    /// hooks still read and those that come. Else the hooks of three worktrees
    /// would take the room from each other at each tool call (032-1245). The
    /// Stop itself always decodes, and the image read least recently goes.
    pub fn fits(&self, wt: &str) -> bool {
        Self::free(&self.0.lock().unwrap(), wt)
    }

    fn free(lines: &HashMap<Arc<str>, Line>, wt: &str) -> bool {
        let line = lines.get(wt);
        let thrown = line.and_then(|l| l.thrown);
        let coming = |l: &Line| l.decoding.is_some() || l.used();
        thrown.is_none_or(|at| at.elapsed() > UNREAD)
            && Self::beside(lines, wt, line.map_or(0, |l| l.checks), coming)
    }

    /// One of any size where no other counts, else as many as fit together.
    fn beside(
        lines: &HashMap<Arc<str>, Line>,
        wt: &str,
        own: usize,
        counts: impl Fn(&Line) -> bool,
    ) -> bool {
        let others = (lines.iter()).filter(|(other, line)| &***other != wt && counts(line));
        let taken: usize = others.map(|(_, line)| line.checks).sum();
        taken == 0 || own + taken <= TOGETHER
    }

    /// `fits` for the counted checks of a decode ahead of its Stop, which then
    /// has its room. The number stays known where it does not fit.
    pub fn admit(&self, wt: &str, checks: usize) -> bool {
        let mut lines = self.0.lock().unwrap();
        lines.entry(wt.into()).or_default().checks = checks;
        let fits = Self::free(&lines, wt);
        if fits {
            Self::clear(&mut lines, checks);
        }
        fits
    }

    /// Keeps what `admit` let in, unless the image of another's Stop has come
    /// meanwhile. That one is of use, and each tool call would try again.
    pub fn keep_ahead(&self, wt: &str, commit: u64, base: &Arc<Base>) {
        let mut lines = self.0.lock().unwrap();
        if Self::beside(&lines, wt, base.records.len(), Line::used) {
            Self::put(&mut lines, wt, commit, base);
        } else if let Some(line) = lines.get_mut(wt) {
            line.thrown = Some(Instant::now());
        }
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
        image.read = Some(Instant::now());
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

    /// A hook of this session did not need the image: its finished read still
    /// held, or it had nothing to tell. The next Stop of its agent needs it.
    pub fn used(&self, by: &Key) {
        let by = by.identity();
        if let Some(line) = self.0.lock().unwrap().get_mut(&*by.worktree_id)
            && let Some(image) = &mut line.image
        {
            image.read = Some(Instant::now());
            image.add(&by.session_id);
        }
    }

    /// The commit that stores the end of its turn lets go of the image, unless
    /// another session in the worktree still uses it. Only time is lost where
    /// the agent goes on after all: its next hook decodes again.
    pub fn turn_ended(&self, wt: &str, session: &str) {
        if let Some(line) = self.0.lock().unwrap().get_mut(wt)
            && let Some(image) = &mut line.image
        {
            image.sessions.retain(|s| s != session);
            if image.sessions.is_empty() {
                image.read = None;
            }
        }
    }

    /// Before a whole read of so many checks: what cannot stay beside its image
    /// goes now, so that a decode never comes on top of all that may be kept.
    pub fn room(&self, wt: &str, checks: usize) {
        let mut lines = self.0.lock().unwrap();
        // An image that is newer than this read stays, and so do the others.
        if lines.get(wt).is_none_or(|l| l.image.is_none()) {
            Self::clear(&mut lines, checks);
        }
    }

    fn clear(lines: &mut HashMap<Arc<str>, Line>, coming: usize) {
        for wt in Self::excess(lines, Line::image, coming, TOGETHER) {
            lines.get_mut(&wt).unwrap().image = None;
        }
    }

    pub fn keep(&self, wt: &str, commit: u64, base: &Arc<Base>) {
        Self::put(&mut self.0.lock().unwrap(), wt, commit, base);
    }

    fn put(lines: &mut HashMap<Arc<str>, Line>, wt: &str, commit: u64, base: &Arc<Base>) {
        let line = lines.entry(wt.into()).or_default();
        if commit < line.since.max(line.revised) {
            return;
        }
        let old = line.image.take();
        let mut image = Image {
            commit,
            base: base.clone(),
            read: Some(Instant::now()),
            refuted: old.as_ref().is_some_and(|i| i.refuted),
            sessions: old.map(|i| i.sessions).unwrap_or_default(),
        };
        image.add(&base.key.identity().session_id);
        line.image = Some(image);
        line.checks = base.records.len();
        line.settle();
        Self::bound(lines, TOGETHER);
    }

    /// The kept counts for `commit`, and the files to read again for it.
    pub fn counts(&self, wt: &str, commit: u64) -> Option<(Arc<Counts>, Vec<TestFileRef>)> {
        let mut lines = self.0.lock().unwrap();
        let line = lines.get_mut(wt)?;
        let kept = line.counts.as_mut().filter(|c| c.commit <= commit)?;
        kept.read = Instant::now();
        let touched = line.touched.iter().filter(|(_, at)| **at > kept.commit);
        let touched = touched.map(|(file, _)| file.clone()).collect();
        Some((kept.counts.clone(), touched))
    }

    pub fn keep_counts(&self, wt: &str, commit: u64, counts: Arc<Counts>) {
        let mut lines = self.0.lock().unwrap();
        let line = lines.entry(wt.into()).or_default();
        let newer = line.counts.as_ref().is_some_and(|c| c.commit > commit);
        if newer || commit < line.since {
            return;
        }
        line.counts = Some(Counted {
            commit,
            counts,
            read: Instant::now(),
        });
        line.settle();
        Self::bound(&mut lines, TOGETHER);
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
        if files.is_empty() && revision.is_none() {
            return;
        }
        let mut lines = self.0.lock().unwrap();
        let line = lines.entry(wt.clone()).or_default();
        line.touched
            .extend(files.into_iter().map(|file| (file, commit)));
        line.revisions
            .extend(revision.map(|revision| (commit, revision)));
        if line.touched.len() > FILES || line.revisions.len() > 64 {
            line.end(commit);
        }
    }

    /// Another worktree took the keys of these files, or of any. A worktree
    /// that no hook has read here needs no list of them.
    pub fn taken(&self, wt: &Arc<str>, commit: u64, files: Option<Vec<TestFileRef>>) {
        let kept = self.0.lock().unwrap().contains_key(wt);
        match files.filter(|_| kept) {
            Some(files) => self.touch(wt, commit, files, None),
            None => self.end(wt, commit),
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

    /// As if the last read had been a minute sooner.
    #[cfg(test)]
    pub fn older(&self) {
        for line in self.0.lock().unwrap().values_mut() {
            line.thrown = line.thrown.map(|at| at - UNREAD);
            let image = line.image.iter_mut().filter_map(|i| i.read.as_mut());
            image
                .chain(line.counts.iter_mut().map(|c| &mut c.read))
                .for_each(|read| *read -= UNREAD);
        }
    }

    /// Lets go of what no hook read for a time. Whether something went and
    /// nothing is left.
    pub fn age(&self) -> bool {
        let mut lines = self.0.lock().unwrap();
        let kept = |lines: &HashMap<_, Line>| {
            let kept = |l: &&Line| l.image.is_some() || l.counts.is_some() || l.decoding.is_some();
            lines.values().filter(kept).count()
        };
        let before = kept(&lines);
        Self::bound(&mut lines, TOGETHER);
        before > 0 && kept(&lines) == 0
    }

    /// Also with a decode that runs: what it is about to keep is of use only to
    /// this chain of commits, which the writer's clean-up ends (032-1235).
    pub fn warm(&self) -> bool {
        let lines = self.0.lock().unwrap();
        (lines.values()).any(|line| line.image.is_some() || line.decoding.is_some())
    }

    #[cfg(test)]
    pub fn holds(&self, wt: &str) -> bool {
        let lines = self.0.lock().unwrap();
        lines.get(wt).is_some_and(|line| line.image.is_some())
    }

    /// One worktree of any size, and more while all fit in `most` checks. The
    /// one read last stays.
    fn bound(lines: &mut HashMap<Arc<str>, Line>, most: usize) {
        for wt in Self::excess(lines, Line::image, 0, most) {
            lines.get_mut(&wt).unwrap().image = None;
        }
        let counts = |l: &Line| {
            let kept = l.counts.as_ref()?;
            Some((Some(kept.read), kept.counts.rows()))
        };
        for wt in Self::excess(lines, counts, 0, most) {
            lines.get_mut(&wt).unwrap().counts = None;
        }
    }

    fn excess(
        lines: &HashMap<Arc<str>, Line>,
        kept: impl Fn(&Line) -> Option<(Option<Instant>, usize)>,
        coming: usize,
        most: usize,
    ) -> Vec<Arc<str>> {
        let mut kept: Vec<_> = (lines.iter())
            .filter_map(|(wt, line)| Some((kept(line)?, wt)))
            .collect();
        kept.sort_by_key(|((read, _), _)| std::cmp::Reverse(*read));
        let mut sum = coming;
        (kept.into_iter().enumerate())
            .filter(|(i, ((read, size), _))| {
                sum += size;
                read.is_none_or(|read| read.elapsed() > UNREAD)
                    || (sum > most && (*i > 0 || coming > 0))
            })
            .map(|(_, (_, wt))| wt.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests;
