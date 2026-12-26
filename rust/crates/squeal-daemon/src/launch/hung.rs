//! Does a daemon that gives no greeting hang, or is it only slow (032-902)? A
//! call can wait 1.8 s at most, and a loaded host can take longer than that.
//! So time alone says nothing. See NOTES.md, "A daemon that hangs".
use crate::{scratch::Scratch, waiter_lock};
use rustix::time::{ClockId, clock_gettime};
use squeal_keys::digest::sha256;
use squeal_presence::host::{ProcStat, read_proc_stat};
use std::{fmt, fs, io};

/// How long a daemon must do nothing at all, from one ungreeted call to a later.
const IDLE_MS: i64 = 10_000;

/// The daemon of the clone hangs. An error of `ensure_live_or_hung`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hung {
    pub pid: u32,
    /// The start time of its process, so another one with its pid is another.
    pub start: i64,
    /// None: its process is stopped. Else for how long it has done nothing.
    pub idle_ms: Option<i64>,
}

impl fmt::Display for Hung {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the daemon does not answer: its process {}", self.pid)?;
        match self.idle_ms {
            None => f.write_str(" is stopped"),
            Some(ms) => {
                let age = squeal_text::daemon::age_text(ms as f64);
                write!(f, " has done nothing for {age}")
            }
        }
    }
}
impl std::error::Error for Hung {}
impl Hung {
    pub fn of(e: &io::Error) -> Option<&Self> {
        e.get_ref()?.downcast_ref()
    }
}

/// `pid` listens and has not greeted this call. An unknown is never "hangs".
pub(super) fn look(scratch: &Scratch, pid: u32) -> Option<io::Error> {
    let process = read_proc_stat(&pid.to_string()).ok()??;
    let start = process.start_time as i64;
    let hung = |idle_ms| {
        let hung = Hung {
            pid,
            start,
            idle_ms,
        };
        Some(io::Error::other(hung))
    };
    if process.state == "T" {
        return hung(None);
    }
    // Suspend does not count: nothing works then.
    let now = clock_gettime(ClockId::Monotonic);
    let now = now.tv_sec * 1000 + now.tv_nsec / 1_000_000;
    let work = work(pid)?;
    let seen = sha256(&[format!("{pid} {start} {:?}", work.ran).as_bytes()]);
    let seen = u64::from_be_bytes(*seen.first_chunk()?);
    let idle = now - waiter_lock::unheard(scratch, seen, now).ok()?;
    if idle < IDLE_MS || work.wants {
        return None;
    }
    hung(Some(idle))
}

/// What all threads of a process have done so far.
#[derive(Debug)]
struct Work {
    /// The threads, each with its nanoseconds on a CPU.
    ran: Vec<(String, u64)>,
    /// One waits for a CPU or a disk. It is slow, whatever it ran.
    wants: bool,
}

fn work(pid: u32) -> Option<Work> {
    let mut work = Work {
        ran: vec![],
        wants: false,
    };
    for task in fs::read_dir(format!("/proc/{pid}/task")).ok()? {
        let task = task.ok()?;
        let id = task.file_name().into_string().ok()?;
        let ran = fs::read_to_string(task.path().join("schedstat")).ok()?;
        let ran = ran.split(' ').next()?.parse().ok()?;
        let ProcStat { state, .. } = read_proc_stat(&id).ok()??;
        work.wants |= !matches!(state.as_str(), "S" | "I");
        work.ran.push((id, ran));
    }
    work.ran.sort();
    Some(work)
}
