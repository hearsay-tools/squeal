//! Pin all reads and mutations to one clone incarnation and registration.
mod checkpoint;
use super::*;
use squeal_daemon::{
    launch,
    scratch::Scratch,
    socket::{self, Explicit, Pong, Refusal, Request},
};
use squeal_store::layout::worktree_id_for;
use std::{io, thread};

pub(crate) struct Live {
    layout: Scratch,
    owner: Pong,
    root: PathBuf,
    registration: String,
    pub end: Instant,
}
const SOCKET: Duration = Duration::from_secs(30);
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
fn budget(end: Instant) -> Instant {
    end.min(Instant::now() + SOCKET)
}
fn call(layout: &Scratch, owner: &Pong, request: &Request, end: Instant) -> io::Result<Value> {
    socket::call(layout, owner, request, budget(end))?.map_err(|why| match why {
        Refusal::Busy => io::ErrorKind::WouldBlock.into(),
        _ => io::Error::other(format!("daemon refused the request ({why:?})")),
    })
}
impl Live {
    pub(crate) fn connect(root: &Path, end: Instant, start: bool) -> io::Result<Self> {
        let (layout, owner) = if start {
            let layout = Scratch::ensure_live(root)?;
            let owner = launch::ensure_live(&layout, end)?;
            (layout, owner)
        } else {
            let layout = Scratch::open_live(root)?;
            let owner = socket::ping(&layout, budget(end))?;
            (layout, owner)
        };
        let id = worktree_id_for(root)?;
        let stats = call(&layout, &owner, &Request::Stats, end)?;
        let registration = match launch::registration(&stats, &owner.incarnation, &id)? {
            Some(id) => id,
            None if start => {
                let settings = crate::daemon::settings(root)?;
                let reply = call(
                    &layout,
                    &owner,
                    &Request::Register {
                        settings,
                        replace: None,
                    },
                    end,
                )?;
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
            end,
        })
    }
    pub fn pause(&self) -> io::Result<()> {
        let remaining = self
            .end
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        thread::sleep(remaining.min(Duration::from_millis(35)));
        Ok(())
    }
    fn send(&self, make: impl FnOnce(PathBuf, String) -> Request) -> io::Result<Value> {
        let req = make(self.root.clone(), self.registration.clone());
        loop {
            match call(&self.layout, &self.owner, &req, self.end) {
                // Only an explicit refusal before admission can be replayed.
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && e.raw_os_error().is_none() => {
                    self.pause()?
                }
                result => return result,
            }
        }
    }
    pub fn wake(&self) -> io::Result<()> {
        // Reach-only callers must not activate a dormant pool. Explicit run
        // opts in before asking for the same remembered reach result.
        self.explicit(Explicit::Wake)?;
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
    pub fn queue(&self, files: Vec<TestFileRef>) -> io::Result<()> {
        let mut pending = files.as_slice();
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
            self.send(|root, registration| Request::Run {
                root,
                registration,
                files: chunk.to_vec(),
                promote_ms: 60_000,
            })?;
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
                action: Explicit::Page { revision, offset },
            });
            let page = match page {
                // The daemon refuses a page of a revision it has left.
                Err(_) if self.revision()? != revision => return Err(changed()),
                page => page?,
            };
            let current = &page["observation"];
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
    pub fn snapshot(&self, refresh: bool, files: bool) -> io::Result<Value> {
        self.send(|root, registration| {
            if refresh {
                Request::Refresh {
                    root,
                    registration,
                    files,
                }
            } else {
                Request::Status {
                    root,
                    registration,
                    files,
                }
            }
        })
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
