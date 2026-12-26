//! What a test starts and does not end is ended with its run (032-990), as the
//! stable does (`src/core/daemon/escaped.ts`). It would answer the next run
//! with the code of the last one.
//!
//! A process counts by one thing only: its own environment holds the mark that
//! this daemon gave to exactly that run, which every child inherits. Never by
//! its command line, its folder or its parent. A process that a test starts
//! with an environment without the mark stays. Elsewhere than on Linux nothing
//! is found and nothing is ended, as in the stable.
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub const VARIABLE: &str = "SQUEAL_DAEMON_CHILD";
/// Between TERM and KILL.
const GRACE: Duration = Duration::from_secs(1);
/// For the kernel to take a killed process away.
const KILLED: Duration = Duration::from_millis(200);
/// Each look after the first finds what the ended ones had started meanwhile.
const ROUNDS: usize = 4;
/// The most that an end takes once `now` is set, beside its looks.
pub(crate) const IN_A_HURRY: Duration = KILLED.saturating_mul(ROUNDS as u32);

/// `<token>:<lane>#<run>`, the form that `squeal ps` reads. The token names the
/// daemon by pid and start, the worktree, and a host whose runs share one mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark(String);

impl Mark {
    /// No two runs at one time may have the same `lane` and `run`.
    pub fn of_run(root: &Path, lane: &str, run: &str) -> Self {
        Self(format!("{}-{}:{lane}#{run}", this_daemon(), tree(root)))
    }
    /// For a host whose processes have one environment in all their runs.
    pub(crate) fn of_host(root: &Path, lane: &str, number: usize) -> Self {
        Self(format!("{}-{}.{number}:{lane}", this_daemon(), tree(root)))
    }
    pub fn value(&self) -> &str {
        &self.0
    }
    /// Ends every process with this mark and waits until it is gone. TERM first,
    /// and KILL a second later or as soon as `now` is set.
    pub fn end(&self, now: &AtomicBool) {
        end(now, |mark, _| mark == self.0);
    }
    /// As `end`, for all of `marks` at once.
    pub(crate) fn end_all(marks: &[Self], now: &AtomicBool) {
        if !marks.is_empty() {
            end(now, |mark, _| marks.iter().any(|m| m.0 == mark));
        }
    }
}

/// A daemon that was killed ended nothing. Ends what runs of it left in this
/// worktree. A daemon that still runs, also one of another version, ends its own.
pub fn end_of_dead_daemons(root: &Path) {
    let tree = tree(root);
    end(&AtomicBool::new(false), |mark, pid| {
        orphaned(mark, &tree) == Some(true) && same_namespace(pid)
    });
}

/// `native-<pid>-<start>`, the start in ticks since the boot.
fn this_daemon() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let pid = std::process::id() as i32;
        format!("native-{pid}-{}", start_of(pid).unwrap_or(0))
    })
}

fn tree(root: &Path) -> String {
    squeal_keys::files::worktree_id(&root.to_string_lossy())
}

fn orphaned(mark: &str, tree: &str) -> Option<bool> {
    let mut parts = mark.strip_prefix("native-")?.splitn(3, '-');
    let pid = parts.next()?.parse().ok()?;
    let start: u64 = parts.next()?.parse().ok()?;
    let own = parts.next()?.split([':', '.']).next()? == tree;
    Some(own && start > 0 && start_of(pid) != Some(start))
}

/// One process across the reuse of its pid.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Process {
    pid: i32,
    start: u64,
}
impl Process {
    fn runs(self) -> bool {
        start_of(self.pid) == Some(self.start)
    }
    /// Looks again right before, so that a signal never meets a reused pid.
    #[allow(unsafe_code)]
    fn signal(self, signal: i32) {
        if self.runs() {
            // SAFETY: kill takes no memory. The pid is a positive one from /proc.
            unsafe { libc::kill(self.pid, signal) };
        }
    }
}

fn end(now: &AtomicBool, carries: impl Fn(&str, i32) -> bool) {
    for _ in 0..ROUNDS {
        let mut left = carriers(&carries);
        if left.is_empty() {
            return;
        }
        for (signal, budget) in [(libc::SIGTERM, GRACE), (libc::SIGKILL, KILLED)] {
            if signal == libc::SIGTERM && now.load(Ordering::Acquire) {
                continue;
            }
            left.iter().for_each(|p| p.signal(signal));
            let start = Instant::now();
            loop {
                left.retain(|p| p.runs());
                let hurry = signal == libc::SIGTERM && now.load(Ordering::Acquire);
                if left.is_empty() || hurry || start.elapsed() >= budget {
                    break;
                }
                thread::sleep(Duration::from_millis(2));
            }
            if left.is_empty() {
                break;
            }
        }
    }
}

/// When a process started, in ticks since the boot. None once it has ended,
/// also while its parent has not taken note of that.
fn start_of(pid: i32) -> Option<u64> {
    let stat = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    // The name before the last bracket can hold anything, also brackets.
    let after = stat.iter().rposition(|b| *b == b')')? + 2;
    let mut fields = stat.get(after..)?.split(|b| *b == b' ');
    if matches!(fields.next()?, b"Z" | b"X") {
        return None;
    }
    std::str::from_utf8(fields.nth(18)?).ok()?.parse().ok()
}

#[cfg(not(target_os = "linux"))]
fn carriers(_: &impl Fn(&str, i32) -> bool) -> Vec<Process> {
    vec![]
}

/// Only processes whose environment this user may read. The start is read for
/// the few that carry the mark, and the mark once more in case the pid was
/// given again in between.
#[cfg(target_os = "linux")]
fn carriers(carries: &impl Fn(&str, i32) -> bool) -> Vec<Process> {
    let names = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let own = std::process::id() as i32;
    let carries = |pid: i32| mark_of(pid).is_some_and(|mark| carries(&mark, pid));
    names
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .filter(|&pid| pid != own && carries(pid))
        .filter_map(|pid| {
            let start = start_of(pid)?;
            carries(pid).then_some(Process { pid, start })
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn mark_of(pid: i32) -> Option<String> {
    let environ = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    let mark = environ.split(|b| *b == 0).find_map(|entry| {
        let value = entry.strip_prefix(VARIABLE.as_bytes())?;
        value.strip_prefix(b"=")
    })?;
    String::from_utf8(mark.to_vec()).ok()
}

/// The pid in a mark means nothing in another namespace, such as a container's.
fn same_namespace(pid: i32) -> bool {
    let of = |pid: &str| std::fs::read_link(format!("/proc/{pid}/ns/pid")).ok();
    of(&pid.to_string()).is_some_and(|theirs| Some(theirs) == of("self"))
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
