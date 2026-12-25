//! Capture group membership before the stop. A pre-existing group member
//! outside the daemon's ancestry is not its child. Never signal a recorded pid.
use super::{Path, legacy, store};
use squeal_ps::host_source;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
};

#[derive(Clone, Copy)]
struct Process {
    parent: i64,
    group: i64,
    start: u64,
}
fn stat(pid: i64) -> Option<Process> {
    let line = fs::read(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = std::str::from_utf8(line.rsplit(|c| *c == b')').next()?)
        .ok()?
        .split_whitespace();
    if matches!(fields.next()?, "Z" | "X") {
        return None;
    }
    Some(Process {
        parent: fields.next()?.parse().ok()?,
        group: fields.next()?.parse().ok()?,
        start: fields.nth(16)?.parse().ok()?,
    })
}
fn processes() -> BTreeMap<i64, Process> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let pid = e.ok()?.file_name().to_str()?.parse().ok()?;
            Some((pid, stat(pid)?))
        })
        .collect()
}
fn ancestor(
    table: &BTreeMap<i64, Process>,
    mut pid: i64,
    check: impl Fn(i64, u64) -> bool,
) -> bool {
    for _ in 0..64 {
        let Some(p) = table.get(&pid) else { break };
        if check(pid, p.start) {
            return true;
        }
        pid = p.parent;
    }
    false
}
pub(super) struct Marks {
    pid: i64,
    start: Option<u64>,
    token: Option<String>,
    group: bool,
    foreign: HashSet<(i64, u64)>,
}
impl Marks {
    pub fn capture(p: &legacy::Ping, r: Option<&store::Record>) -> Self {
        let pid = p.pid;
        let token = r.filter(|r| p.matches(r)).and_then(|r| r.token.clone());
        let process = stat(pid);
        let group = process.is_some_and(|s| s.group == pid);
        let mut foreign = HashSet::new();
        if group {
            let table = processes();
            for (&id, s) in &table {
                if s.group == pid && !ancestor(&table, id, |a, _| a == pid) {
                    foreign.insert((id, s.start));
                }
            }
        }
        Self {
            pid,
            start: process.map(|s| s.start),
            token,
            group,
            foreign,
        }
    }
    pub fn runs(&self) -> bool {
        self.start.map_or_else(
            || squeal_presence::host::pid_runs(self.pid),
            |start| stat(self.pid).is_some_and(|p| p.start == start),
        )
    }
    pub fn traced(&self) -> bool {
        cfg!(target_os = "linux") && (self.group || self.token.is_some())
    }
    pub fn left(&self) -> Vec<String> {
        if !self.traced() {
            return vec![];
        }
        let Some(source) = host_source() else {
            return vec![];
        };
        let table = processes();
        let mut left = vec![];
        for (&pid, s) in &table {
            if pid == self.pid || pid == i64::from(std::process::id()) {
                continue;
            }
            let marked = || {
                self.token.as_deref().is_some_and(|token| {
                    source
                        .mark_of(pid as f64)
                        .is_some_and(|m| m.split(':').next() == Some(token))
                })
            };
            if (self.group && s.group == self.pid || marked())
                && !ancestor(&table, pid, |a, t| self.foreign.contains(&(a, t)))
            {
                let args = source.cmdline(pid as f64).unwrap_or_default().join(" ");
                if stat(pid).is_some_and(|p| p.start == s.start) {
                    left.push(format!("pid {pid} {args}").trim_end().to_owned());
                }
            }
        }
        left
    }
}
// Even without a responding socket the lock may identify its holder.
pub(in crate::lifecycle) fn holders(path: &Path) -> String {
    holder_pids(path)
        .unwrap_or_default()
        .into_iter()
        .map(|p| format!("; pid {p} still runs"))
        .collect()
}
/// Who has `path` open. A daemon got its lifetime lock from its launcher, and
/// `/proc/locks` names that one, which has ended (032-713).
pub(in crate::lifecycle) fn openers(path: &Path) -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let Ok(file) = fs::metadata(path) else {
        return vec![];
    };
    let opened = |pid: &u32| {
        let fds = fs::read_dir(format!("/proc/{pid}/fd"));
        fds.into_iter().flatten().flatten().any(|fd| {
            fs::metadata(fd.path()).is_ok_and(|m| (m.dev(), m.ino()) == (file.dev(), file.ino()))
        })
    };
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .filter(|pid| *pid != std::process::id())
        .filter(opened)
        .collect()
}
/// The pids holding `path` (`/proc/locks`); `None` when that is unreadable.
pub(in crate::lifecycle) fn holder_pids(path: &Path) -> Option<Vec<f64>> {
    let source = host_source()?;
    let key = source.file_key(path)?;
    let locks = source.locks()?;
    Some(
        locks
            .into_iter()
            .filter(|l| l.file == key && !l.blocked)
            .filter_map(|l| l.pid)
            .collect(),
    )
}
