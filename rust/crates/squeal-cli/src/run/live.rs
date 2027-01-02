//! Pin all reads and mutations to one clone incarnation and registration.
#[cfg(test)]
mod cap;
mod checkpoint;
mod kept;
pub(super) use kept::pending;
#[cfg(test)]
mod paced;
use super::*;
use squeal_daemon::{
    launch,
    scratch::Scratch,
    socket::{self, Explicit, Pong, Request},
};
use squeal_store::layout::worktree_id_for;
use std::{io, thread};

pub(crate) struct Live {
    layout: Scratch,
    owner: Pong,
    root: PathBuf,
    registration: String,
    /// This command registered it.
    ours: bool,
    pub end: Instant,
    /// How long one request may take; `end` bounds them all.
    cap: Duration,
}
const SOCKET: Duration = Duration::from_secs(30);
/// A request carries its deadline in whole milliseconds, so the daemon can hang up
/// this much before the caller's own deadline.
const EARLY: Duration = Duration::from_millis(5);
const SOON: Duration = Duration::from_millis(35);
/// 032-638: a wait that is older than `PATIENT` asks less often. Each question costs
/// processor time that the tests need. The end of a run is still shown within 250 ms.
const LATER: Duration = Duration::from_millis(200);
const PATIENT: Duration = Duration::from_secs(1);
const GIVES_UP: Duration = Duration::from_secs(30);
/// More than anybody asks for. `--wait` without a number is ten years.
const NO_LIMIT: Duration = Duration::from_secs(31_536_000);
/// A revision or a re-key landed between two pages of one inventory.
pub(crate) fn moved(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::Interrupted
}
/// Reads until no publication lands between two pages; `pause` ends it at the deadline.
fn whole(
    mut read: impl FnMut() -> io::Result<Value>,
    mut pause: impl FnMut() -> io::Result<()>,
) -> io::Result<Value> {
    loop {
        match read() {
            Err(e) if moved(&e) => pause()?,
            answer => return answer,
        }
    }
}
fn budget(end: Instant, cap: Duration) -> Instant {
    end.min(Instant::now() + cap)
}
fn call(layout: &Scratch, owner: &Pong, request: &Request, by: Instant) -> io::Result<Value> {
    ask(layout, owner, request, by)?.map_err(serving::refused)
}
fn ask(
    layout: &Scratch,
    owner: &Pong,
    request: &Request,
    by: Instant,
) -> io::Result<socket::Reply> {
    socket::call(layout, owner, request, by).map_err(|e| {
        if serving::cut_short(&e, by) {
            io::ErrorKind::TimedOut.into()
        } else {
            serving::lost(layout, owner, e, by)
        }
    })
}
#[derive(Debug)]
pub(super) struct Stopped;
impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the daemon is stopped for this worktree; squeal start resumes it")
    }
}
impl std::error::Error for Stopped {}

impl Live {
    pub(crate) fn connect(root: &Path, end: Instant, start: bool) -> io::Result<Self> {
        let allowed = |layout: &Scratch| -> io::Result<()> {
            if crate::lifecycle::until_start(layout, root, end)
                .map_err(|e| io::Error::other(e.to_string()))?
            {
                return Err(io::Error::other(Stopped));
            }
            Ok(())
        };
        let (layout, owner) = if start {
            let layout = Scratch::ensure_live(root)?;
            allowed(&layout)?;
            let owner = launch::ensure_live(&layout, end)?;
            (layout, owner)
        } else {
            let layout = Scratch::open_live(root)?;
            let owner = socket::ping(&layout, budget(end, SOCKET))?;
            (layout, owner)
        };
        let id = worktree_id_for(root)?;
        let call = |request: &Request| {
            serving::answered(end, || ask(&layout, &owner, request, budget(end, SOCKET)))
        };
        let stats = call(&Request::Locate(root.into()))?;
        let joined = serving::registration(&stats, &owner, &id)?;
        let ours = joined.is_none();
        let registration = match joined {
            Some(id) => id,
            None if start => {
                let settings = crate::daemon::settings(root)?;
                // A stop could have landed during launch.
                allowed(&layout)?;
                let reply = call(&Request::Register {
                    settings,
                    replace: None,
                })?;
                reply["registration"]
                    .as_str()
                    .ok_or(io::ErrorKind::InvalidData)?
                    .into()
            }
            None => return Err(io::ErrorKind::NotFound.into()),
        };
        Ok(Self {
            layout,
            owner,
            root: root.into(),
            registration,
            ours,
            end,
            cap: SOCKET,
        })
    }
    pub fn pause(&self) -> io::Result<()> {
        self.sleep(SOON)
    }
    /// The pause between two looks of a wait that began at `since`.
    pub fn rest(&self, since: Instant) -> io::Result<()> {
        self.sleep(if since.elapsed() < PATIENT {
            SOON
        } else {
            LATER
        })
    }
    /// A wait that began at `since` has no limit of its own, and has lasted for so
    /// long that it ends if only a folder in which somebody writes holds it up (032-1394).
    pub fn gives_up(&self, since: Instant) -> bool {
        since.elapsed() >= GIVES_UP && self.end.saturating_duration_since(since) >= NO_LIMIT
    }
    fn sleep(&self, pause: Duration) -> io::Result<()> {
        let remaining = self
            .end
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        thread::sleep(remaining.min(pause));
        Ok(())
    }
    fn send(&self, make: impl FnOnce(PathBuf, String) -> Request) -> io::Result<Value> {
        let req = make(self.root.clone(), self.registration.clone());
        let mut busy = false;
        loop {
            match call(&self.layout, &self.owner, &req, budget(self.end, self.cap)) {
                // Only an explicit refusal before admission can be replayed.
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && e.raw_os_error().is_none() => {
                    busy = true;
                    let _ = self.pause();
                }
                Err(e) if busy && e.kind() == io::ErrorKind::TimedOut => {
                    return Err(serving::busy());
                }
                result => return result.map_err(|e| serving::owned(e, self.ours)),
            }
        }
    }
    /// `full` is the lane (`--fast`) of a run that asks for a whole one next.
    pub fn wake(&self, full: Option<bool>) -> io::Result<()> {
        // Reach-only callers must not activate a dormant pool. Explicit run
        // opts in before asking for the same remembered reach result.
        self.explicit(Explicit::Wake(full))?;
        let mut payload = object! {"type"=>"remote-reach-now"};
        loop {
            let reply = self.send(|root, registration| Request::Remote {
                root,
                registration,
                payload,
            })?;
            if let Some(e) = reply["error"].as_str() {
                return Err(io::Error::other(e.to_owned()));
            }
            if reply["settled"].as_bool() == Some(true) {
                return Ok(());
            }
            payload =
                object! {"type"=>"remote-reach-now-status","requestId"=>reply["requestId"].clone()};
            self.pause()?;
        }
    }
    pub fn explicit(&self, action: Explicit) -> io::Result<()> {
        self.send(|root, registration| Request::Explicit {
            root,
            registration,
            action,
        })
        .map(drop)
    }
    /// Whether files without a result are being listed again, as the store has
    /// one that they can take (032-1024).
    pub fn take_stored(&self) -> io::Result<bool> {
        let reply = self.send(|root, registration| Request::Explicit {
            root,
            registration,
            action: Explicit::Stored,
        })?;
        reply["listing"]
            .as_bool()
            .ok_or(io::ErrorKind::InvalidData.into())
    }
    pub fn queue(&self, files: &[TestFileRef]) -> io::Result<()> {
        self.ask(files, |root, registration, files| Request::Run {
            root,
            registration,
            files,
            promote_ms: 60_000,
        })
    }
    /// The same request, for files whose keys moved since.
    pub fn queue_again(&self, files: &[TestFileRef]) -> io::Result<()> {
        self.ask(files, |root, registration, files| Request::Explicit {
            root,
            registration,
            action: Explicit::Again(files),
        })
    }
    fn ask(
        &self,
        mut pending: &[TestFileRef],
        request: impl Fn(PathBuf, String, Vec<TestFileRef>) -> Request,
    ) -> io::Result<()> {
        while !pending.is_empty() {
            // Count the escaped names too. Leave room for root, pins and framing.
            let mut left = 220 * 1024usize;
            let count = pending
                .iter()
                .take(1024)
                .take_while(|file| {
                    let n = squeal_json::to_string(&file.json()).len() + 1;
                    let Some(rest) = left.checked_sub(n) else {
                        return false;
                    };
                    left = rest;
                    true
                })
                .count();
            if count == 0 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let (chunk, rest) = pending.split_at(count);
            pending = rest;
            self.send(|root, registration| request(root, registration, chunk.to_vec()))?;
        }
        Ok(())
    }
    /// The refreshed inventory a request selects from. A listing can land while it is read,
    /// as when a failed runner comes back; the request then reads the newer one.
    pub fn refreshed(&self) -> io::Result<Value> {
        whole(|| self.inventory(true), || self.pause())
    }
    /// One compact control cut, then bounded detail pages. Registration is
    /// pinned by send; a re-key can withdraw a listing even at the same revision.
    pub fn inventory(&self, refresh: bool) -> io::Result<Value> {
        let compact = self.snapshot(refresh, false)?;
        let obs = &compact["observation"];
        if obs["awaitingInstall"].as_bool() == Some(true) {
            return Ok(
                object! {"observation"=>obs.clone(), "withdrawals"=>obs["withdrawals"].as_i64().unwrap_or_default()},
            );
        }
        if obs["ready"].as_bool() != Some(true)
            || obs["quiet"].as_bool() != Some(false)
            || obs["conflict"].as_bool() != Some(false)
        {
            return Ok(compact);
        }
        let revision = obs["revision"].as_i64().ok_or(io::ErrorKind::InvalidData)?;
        let total = obs["fileCount"]
            .as_i64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(io::ErrorKind::InvalidData)?;
        let changed = || {
            io::Error::new(
                io::ErrorKind::Interrupted,
                "the inventory changed during selection",
            )
        };
        let mut files = vec![];
        let mut fence = None;
        loop {
            let offset = files.len() as u32;
            let page = self.send(|root, registration| Request::Explicit {
                root,
                registration,
                action: Explicit::Page {
                    revision,
                    offset,
                    rest: None,
                },
            });
            let page = match page {
                // The daemon refuses a page of a revision it has left.
                Err(_) if self.revision()? != revision => return Err(changed()),
                page => page?,
            };
            let current = &page["observation"];
            // Beside a run the daemon gives a list that it has not confirmed, for the display
            // only (032-1333). A request selects from a confirmed one.
            if current["ready"].as_bool() != Some(true) {
                self.pause().map_err(|_| serving::busy())?;
                continue;
            }
            let withdrawals = page["withdrawals"]
                .as_i64()
                .ok_or(io::ErrorKind::InvalidData)?;
            let rows = page["files"].as_array().ok_or(io::ErrorKind::InvalidData)?;
            if current["revision"] != revision
                || current["fileCount"] != i64::from(total)
                || fence
                    .replace(withdrawals)
                    .is_some_and(|prior| prior != withdrawals)
                || (rows.is_empty() && offset != total)
                || rows.len() > (total - offset) as usize
            {
                return Err(changed());
            }
            files.extend_from_slice(rows);
            if files.len() == total as usize {
                return Ok(
                    object! {"observation"=>current.clone(), "files"=>files, "withdrawals"=>withdrawals},
                );
            }
        }
    }
    pub fn revision(&self) -> io::Result<i64> {
        self.snapshot(false, false)?["observation"]["revision"]
            .as_i64()
            .ok_or(io::ErrorKind::InvalidData.into())
    }
    /// A listing can take longer than the cap of one request. This only reads, so it
    /// asks again until `end`. A request that starts or queues work never does (032-547).
    pub fn snapshot(&self, refresh: bool, files: bool) -> io::Result<Value> {
        loop {
            let reply = self.send(|root, registration| {
                if refresh {
                    Request::Refresh {
                        root,
                        registration,
                        files,
                        rest: false,
                    }
                } else {
                    Request::Status {
                        root,
                        registration,
                        files,
                    }
                }
            });
            match reply {
                Err(e)
                    if e.kind() == io::ErrorKind::TimedOut && Instant::now() + EARLY < self.end => {
                }
                reply => return reply,
            }
        }
    }
    pub fn checkpoint(&self, path: Option<&str>, wait: bool) -> io::Result<Value> {
        self.send(|root, registration| Request::Checkpoint {
            root,
            registration,
            query: socket::Checkpoint {
                files: path.into_iter().map(String::from).collect(),
                selection: path.is_some(),
                wait,
                refresh: wait,
                analysis: false,
                // The read behind a report names no path and waits for nothing.
                queue: path.is_none() && !wait,
                rest: None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Value, io, whole};

    #[test]
    fn a_listing_that_lands_between_two_pages_is_read_again() {
        let mut reads = 0;
        let read = || {
            reads += 1;
            if reads < 3 {
                return Err(io::ErrorKind::Interrupted.into());
            }
            Ok(Value::from(7))
        };
        assert_eq!(whole(read, || Ok(())).unwrap(), Value::from(7));
        assert_eq!(reads, 3);
    }

    #[test]
    fn a_listing_that_keeps_moving_ends_at_the_deadline_and_other_errors_at_once() {
        let end = |kind: io::ErrorKind| {
            let mut left = 2;
            let pause = || {
                left -= 1;
                if left < 0 {
                    Err(io::ErrorKind::TimedOut.into())
                } else {
                    Ok(())
                }
            };
            whole(|| Err(kind.into()), pause).unwrap_err().kind()
        };
        assert_eq!(end(io::ErrorKind::Interrupted), io::ErrorKind::TimedOut);
        assert_eq!(
            end(io::ErrorKind::ConnectionReset),
            io::ErrorKind::ConnectionReset
        );
    }
}
