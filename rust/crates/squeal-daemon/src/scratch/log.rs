//! The stable release's own daemon log. A detached daemon's stderr is /dev/null.
use super::Scratch;
use squeal_store::StoreKind;
use std::{fs, io::Write, time::SystemTime};

const MAX: u64 = 1 << 20;

impl Scratch {
    /// One line in `logs/daemon-<worktree id>.log`. Best effort: no caller may
    /// fail or wait because of it.
    pub(crate) fn log(&self, worktree: &str, text: &str) {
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
            let ms = SystemTime::UNIX_EPOCH.elapsed().ok()?.as_millis() as f64;
            let at = squeal_zone::iso::iso_string(ms).ok()?;
            let line = format!("{at} [{}] squeal daemon: {text}\n", std::process::id());
            let mut open = fs::OpenOptions::new();
            let mut file = open.create(true).append(true).open(path).ok()?;
            file.write_all(line.as_bytes()).ok()
        };
        let _ = write();
    }
}
