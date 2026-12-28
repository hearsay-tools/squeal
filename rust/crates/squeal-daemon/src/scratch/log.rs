//! The stable release's own daemon log. A detached daemon's stderr is /dev/null.
use super::Scratch;
use crate::panics;
use squeal_store::{StoreKind, layout};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom, Write},
    path::PathBuf,
    sync::{OnceLock, mpsc},
    thread,
    time::SystemTime,
};

const MAX: u64 = 1 << 20;
const ENDED: &str = "ended with an error: ";

impl Scratch {
    /// One line in `logs/daemon-<worktree id>.log`. Best effort: no caller may
    /// fail or wait because of it.
    pub(crate) fn log(&self, worktree: &str, text: &str) {
        self.log_at(SystemTime::now(), worktree, text);
    }

    /// The same, for a hook: its answer must not wait for the disk.
    pub(crate) fn log_later(&self, worktree: &str, text: String) {
        static LATER: OnceLock<Later> = OnceLock::new();
        let (scratch, worktree, at) = (self.clone(), worktree.to_owned(), SystemTime::now());
        LATER.get_or_init(Later::new).put(move || {
            #[cfg(test)]
            drop(BLOCKED.lock());
            scratch.log_at(at, &worktree, &text);
        });
    }

    fn log_path(&self, worktree: &str) -> Option<PathBuf> {
        let logs = self.database(StoreKind::Main).ok()?.with_file_name("logs");
        Some(logs.join(format!("daemon-{worktree}.log")))
    }

    /// The clone's own worktree, for a daemon that serves none yet.
    pub(super) fn own_log(&self) -> Option<String> {
        layout::worktree_id_for(self.common.parent()?).ok()
    }

    /// Why this process, a detached daemon, ends (032-711).
    pub fn log_ended(&self, e: &io::Error) {
        if let Some(id) = self.own_log() {
            let why = e.to_string().replace('\n', " ");
            let after = panics::last().map_or(String::new(), |p| format!(", after a thread {p}"));
            self.log(&id, &format!("{ENDED}{why}{after}"));
        }
    }

    /// The same for a panic, which no caller comes back from.
    pub(crate) fn log_panicked(&self, panic: &str) {
        if let Some(id) = self.own_log() {
            self.log(&id, &format!("{ENDED}{panic}"));
        }
    }

    /// What `log_ended` wrote as the process `pid`, for its launcher.
    pub(crate) fn ended(&self, pid: u32) -> Option<String> {
        let mut file = fs::File::open(self.log_path(&self.own_log()?)?).ok()?;
        let from = file.metadata().ok()?.len().saturating_sub(4096);
        file.seek(SeekFrom::Start(from)).ok()?;
        let mut tail = vec![];
        file.take(4096).read_to_end(&mut tail).ok()?;
        let tail = String::from_utf8_lossy(&tail);
        let (_, why) = tail
            .lines()
            .last()?
            .split_once(&format!(" [{pid}] squeal daemon: {ENDED}"))?;
        Some(why.to_owned())
    }

    fn log_at(&self, at: SystemTime, worktree: &str, text: &str) {
        if !self.is_live() {
            return eprintln!("squeal daemon: {text}"); // A development layout is closed.
        }
        let write = || -> Option<()> {
            let path = self.log_path(worktree)?;
            fs::create_dir_all(path.parent()?).ok()?;
            if path.metadata().is_ok_and(|m| m.len() > MAX) {
                fs::rename(&path, path.with_extension("log.1")).ok()?;
            }
            let ms = at.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis() as f64;
            let at = squeal_zone::iso::iso_string(ms).ok()?;
            let line = format!("{at} [{}] squeal daemon: {text}\n", std::process::id());
            let mut open = fs::OpenOptions::new();
            let mut file = open.create(true).append(true).open(path).ok()?;
            file.write_all(line.as_bytes()).ok()
        };
        let _ = write();
    }
}

/// Holds every line of `log_later` back.
#[cfg(test)]
pub(crate) static BLOCKED: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// One thread that writes lines nobody waits for. Beyond the queue they are
/// dropped, as when no thread can start.
struct Later(mpsc::SyncSender<Line>);
type Line = Box<dyn FnOnce() + Send>;

impl Later {
    const QUEUE: usize = 64;

    fn new() -> Self {
        let (lines, queue) = mpsc::sync_channel::<Line>(Self::QUEUE);
        let write = move || queue.into_iter().for_each(|line| line());
        let _ = thread::Builder::new().name("hook-log".into()).spawn(write);
        Self(lines)
    }

    fn put(&self, line: impl FnOnce() + Send + 'static) {
        let _ = self.0.try_send(Box::new(line));
    }
}

#[test]
fn a_blocked_log_holds_nobody_and_drops_what_is_too_much() {
    let later = Later::new();
    let (release, blocked) = mpsc::channel::<()>();
    let (started, start) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    later.put(move || {
        started.send(()).unwrap();
        let _ = blocked.recv();
    });
    start.recv().unwrap();
    for n in 0..Later::QUEUE + 10 {
        let tell = tell.clone();
        later.put(move || tell.send(n).unwrap());
    }
    drop((release, tell));
    assert!(told.iter().eq(0..Later::QUEUE));
}
