//! The stable release's own daemon log. A detached daemon's stderr is /dev/null.
use super::Scratch;
use squeal_store::StoreKind;
use std::{
    fs,
    io::Write,
    sync::{OnceLock, mpsc},
    thread,
    time::SystemTime,
};

const MAX: u64 = 1 << 20;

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

    fn log_at(&self, at: SystemTime, worktree: &str, text: &str) {
        if !self.is_live() {
            return eprintln!("squeal daemon: {text}"); // A development layout is closed.
        }
        let write = || -> Option<()> {
            let logs = self.database(StoreKind::Main).ok()?.with_file_name("logs");
            fs::create_dir_all(&logs).ok()?;
            let path = logs.join(format!("daemon-{worktree}.log"));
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
