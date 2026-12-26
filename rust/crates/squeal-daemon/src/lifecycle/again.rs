//! A registration and a hook with news read all states of a worktree. After a pause the system
//! has often dropped them from memory, and SQLite then reads one page after the
//! other: 0.4 to 1.2 s for 46,800 checks. So other threads read them ahead of
//! it (032-871). They only fill the memory of the system: the hook reads for
//! itself, and waits neither for them nor for the question if they are needed.
use super::{Owner, beside::STATES};
use crate::{scratch::Scratch, writer};
use squeal_store::StoreKind::Main;
use std::{
    fs::{File, Metadata},
    io,
    os::unix::fs::{FileExt, MetadataExt},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

/// States of a worktree, spread over all of them.
const SAMPLE: &str = "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<31),
    e(first,last) AS (SELECT
        (SELECT min(check_id) FROM known_states WHERE worktree_id=?1),
        (SELECT max(check_id) FROM known_states WHERE worktree_id=?1))
    SELECT sum(length(s.validity)+length(c.full_name))
    FROM e CROSS JOIN n CROSS JOIN known_states s ON s.worktree_id=?1 AND s.check_id=(
        SELECT min(check_id) FROM known_states
        WHERE worktree_id=?1 AND check_id>=first+i*(last-first)/32)
    CROSS JOIN checks c ON c.id=s.check_id";
/// From memory the sample takes a fifth of this. One read of a disk is hardly
/// faster.
const IN_MEMORY: Duration = Duration::from_millis(1);
const OPEN: Duration = Duration::from_secs(5);
/// A larger store is not read whole.
const WHOLE: u64 = 256 << 20;

#[derive(Default)]
pub(super) struct Again {
    /// One at a time, of any worktree: they share the store and its disk.
    reads: Arc<AtomicBool>,
    /// The daemon stops, and no read begins or goes on.
    pub(super) ended: Arc<AtomicBool>,
    /// The log says once that the store is too large.
    large: Arc<AtomicBool>,
    #[cfg(test)]
    watch: Mutex<Option<WatchAgain>>,
}

/// Holds the next read until it is told where to read. The sample counts as
/// slow from `limit` on. Then it tells how many states it read, `None` if they
/// were in memory.
#[cfg(test)]
pub(crate) struct WatchAgain {
    pub limit: Duration,
    pub hold: std::sync::mpsc::Receiver<Scratch>,
    pub ended: std::sync::mpsc::Sender<io::Result<Option<i64>>>,
}

#[cfg(test)]
impl WatchAgain {
    fn run(self, mut job: Job, one: One) {
        job.scratch = self.hold.recv().unwrap();
        job.limit = self.limit;
        let read = job.run();
        drop(one);
        self.ended.send(read).unwrap();
    }
}

/// The one read of now. It also ends with a panic.
pub(super) struct One(Arc<AtomicBool>);
impl Drop for One {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

pub(super) struct Job {
    scratch: Scratch,
    worktree: String,
    limit: Duration,
    ended: Arc<AtomicBool>,
    large: Arc<AtomicBool>,
}

impl Job {
    fn run(&self) -> io::Result<Option<i64>> {
        if !self.file()? {
            return Ok(None);
        }
        STATES
            .read(&self.scratch, &self.worktree, &self.ended)
            .map(Some)
    }

    /// Reads the file in one go if the states are not in memory: whether so.
    pub(super) fn file(&self) -> io::Result<bool> {
        let slow = writer::snapshot_until(&self.scratch, Main, Instant::now() + OPEN, |db| {
            let began = Instant::now();
            db.query_row(SAMPLE, [&self.worktree], |_| Ok(()))?;
            Ok(began.elapsed() >= self.limit)
        })?;
        if slow {
            // Without it the readers only have more to do.
            let _ = self.whole();
        }
        Ok(slow)
    }

    /// The store's file from its start to its end. The states of a worktree lie
    /// in small places all over it: 12 MB in 2,500 of them take a disk longer
    /// than 77 MB in one go, and some disks count the reads and not the bytes.
    /// (`posix_fadvise` asks for no more than the first piece.)
    fn whole(&self) -> io::Result<()> {
        let path = self.scratch.database(Main)?;
        let size = path.symlink_metadata()?.len();
        if size > WHOLE {
            if !self.large.swap(true, Relaxed) {
                let line = format!(
                    "read ahead: store.sqlite has {} MB, more than the {} MB that are read in one go; only the states of a worktree are",
                    size >> 20,
                    WHOLE >> 20
                );
                self.scratch.log_later(&self.worktree, line);
            }
            return Ok(());
        }
        let file = never_closed(&path)?;
        let mut piece = vec![0; 1 << 20];
        let mut at = 0;
        while !self.ended.load(Relaxed) {
            match file.read_at(&mut piece, at)? {
                0 => break,
                read => at += read as u64,
            }
        }
        Ok(())
    }
}

/// A process that closes any handle of a file loses all POSIX locks it has on
/// that file, those of SQLite too. Another process could then take the store's
/// log away from this daemon. So a handle of a store stays open, one for each
/// file, as long as the process lives.
fn never_closed(path: &Path) -> io::Result<&'static File> {
    static OPEN: Mutex<Vec<((u64, u64), &'static File)>> = Mutex::new(Vec::new());
    let id = |m: &Metadata| (m.dev(), m.ino());
    let mut open = OPEN.lock().unwrap();
    let named = id(&path.symlink_metadata()?);
    if let Some((_, file)) = open.iter().find(|(id, _)| *id == named) {
        return Ok(file);
    }
    // Leaked before anything can fail.
    let file: &'static File = Box::leak(Box::new(File::open(path)?));
    open.push((id(&file.metadata()?), file));
    Ok(file)
}

impl Owner {
    /// None beside another one, without a service and after a stop.
    pub(super) fn ahead(&self, worktree: &str) -> Option<(Job, One)> {
        let again = &self.again;
        if !self.beside.of_service() || again.ended.load(Relaxed) || again.reads.swap(true, Relaxed)
        {
            return None;
        }
        let job = Job {
            scratch: self.scratch.clone(),
            worktree: worktree.to_owned(),
            limit: IN_MEMORY,
            ended: again.ended.clone(),
            large: again.large.clone(),
        };
        Some((job, One(again.reads.clone())))
    }

    /// For a hook that is about to tell news of tests.
    pub(crate) fn read_again(&self, worktree: &str) {
        let Some((job, one)) = self.ahead(worktree) else {
            return;
        };
        #[cfg(test)]
        let watch = self.again.watch.lock().unwrap().take();
        let read = move || {
            #[cfg(test)]
            if let Some(watch) = watch {
                return watch.run(job, one);
            }
            // Its result and its errors go nowhere.
            let _ = job.run();
            drop(one);
        };
        // Without a thread the hook reads alone, as before.
        let _ = thread::Builder::new().name("read-again".into()).spawn(read);
    }

    /// The daemon stops. It does not wait for a read: a disk may hang.
    pub(crate) fn read_no_more(&self) {
        self.again.ended.store(true, Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn watch_again(&self, watch: WatchAgain) {
        *self.again.watch.lock().unwrap() = Some(watch);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::writer::Writers;
    use std::os::unix::fs::PermissionsExt;

    /// Whether this process has a POSIX lock on the file. The kernel gives its
    /// list in pieces. While other tests lock and unlock, an entry can be left
    /// out of one look. A lock that is lost does not come back.
    fn locked(ino: u64) -> bool {
        let (pid, end) = (std::process::id().to_string(), format!(":{ino}"));
        let mine = |line: &str| {
            let words: Vec<_> = line.split_whitespace().collect();
            words[1] == "POSIX" && words[4] == pid && words[5].ends_with(&end)
        };
        (0..100).any(|_| {
            let text = std::fs::read_to_string("/proc/locks").unwrap();
            text.lines().any(mine)
        })
    }

    #[test]
    fn a_read_of_the_whole_store_leaves_the_locks_of_sqlite() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let _writers = Writers::open(&scratch).unwrap();
        writer::snapshot(&scratch, Main, |_| Ok(())).unwrap();
        let ino = scratch.database(Main).unwrap().metadata().unwrap().ino();
        assert!(locked(ino), "SQLite holds the store");
        let job = Job {
            scratch,
            worktree: "w".into(),
            limit: Duration::ZERO,
            ended: Default::default(),
            large: Default::default(),
        };
        for _ in 0..2 {
            job.run().unwrap();
            assert!(locked(ino));
        }
    }
}
