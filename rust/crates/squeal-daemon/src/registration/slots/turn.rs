//! Stable's one-turn handover (`slow/slot-files.ts`). A sibling signals
//! the holder in memory. A different process sees a fresh waiter file.
use super::*;
use std::time::{Duration, Instant};

const FRESH: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct Turns {
    last: HashMap<String, Signal>,
    marks: HashMap<PathBuf, Instant>,
}

fn prefix(group: &str) -> String {
    if group == "slow" {
        "slow.wait.".into()
    } else {
        format!("group.{group}.wait.")
    }
}

impl Turns {
    /// A mark is never a lock. Skip one attempt only, even if a dead
    /// process left its mark here. Only after the directory was checked.
    pub fn yields(&mut self, group: &str, dir: &Path) -> io::Result<bool> {
        let Some(signal) = self.last.remove(group) else {
            return Ok(false);
        };
        if signal.load(Ordering::Relaxed) {
            return Ok(true);
        }
        let prefix = prefix(group);
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if !entry.file_name().to_string_lossy().starts_with(&prefix) {
                continue;
            }
            match entry.metadata() {
                Ok(stat) if stat.modified()?.elapsed().unwrap_or_default() < FRESH => {
                    return Ok(true);
                }
                Ok(_) => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
        Ok(false)
    }

    pub fn record(
        &mut self,
        group: &str,
        dir: &Path,
        id: &str,
        took: Option<Signal>,
    ) -> io::Result<()> {
        let key = &squeal_keys::digest::sha256_hex(&[id.as_bytes()])[..16];
        let path = dir.join(format!("{}{key}", prefix(group)));
        if let Some(signal) = took {
            self.last.insert(group.to_owned(), signal);
            if self.marks.remove(&path).is_some() {
                unmark(&path)?;
            }
        } else if self
            .marks
            .get(&path)
            .is_none_or(|at| at.elapsed() >= FRESH / 3)
        {
            // Never open an existing file for writing: even a hard link
            // to a permit could then release a process's SQLite locks.
            let tmp = dir.join(format!(".wait.{}", random_hex()?));
            let mut f = fs::File::options()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp)?;
            if let Err(e) = writeln!(f, "{id}").and_then(|_| fs::rename(&tmp, &path)) {
                fs::remove_file(tmp)?;
                return Err(e);
            }
            self.marks.insert(path, Instant::now());
        }
        Ok(())
    }
}

fn unmark(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

impl Drop for Turns {
    fn drop(&mut self) {
        for path in self.marks.keys() {
            if let Err(e) = unmark(path) {
                eprintln!("clearing {}: {e}", path.display());
            }
        }
    }
}
