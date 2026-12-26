//! All calls after discovery name both the clone incarnation and the root's registration.
use crate::serving;
use squeal_daemon::{
    launch,
    scratch::Scratch,
    socket::{self, Checkpoint, Explicit, Lifecycle, Pong, Request},
};
use squeal_json::Value;
use squeal_states::{NEWEST_RUN, newest_run};
use squeal_store::{StoreKind, layout::worktree_id_for, repos::TestFileRef};
use std::{
    io,
    path::{Path, PathBuf},
    time::Instant,
};

pub(crate) struct Live {
    layout: Scratch,
    owner: Pong,
    root: PathBuf,
    registration: String,
    /// This command registered it.
    ours: bool,
}

/// A failed connection that a running daemon can cause: busy, starting, of
/// another version. The others say that none listens here.
pub(super) fn silent(e: &io::Error) -> bool {
    use io::ErrorKind::*;
    matches!(
        e.kind(),
        WouldBlock | TimedOut | InvalidData | UnexpectedEof | ConnectionReset | BrokenPipe
    )
}

/// The daemon that serves this worktree left a question open: it refused as
/// busy, or the question's own limit came first. One that ended did not.
pub(super) fn overdue(e: &io::Error, by: Instant) -> bool {
    super::move_up::busy(e) || !serving::is_ended(e) && Instant::now() + serving::AGAIN >= by
}

impl Live {
    pub(super) fn discover(root: &Path, end: Instant) -> io::Result<Self> {
        let mut by = end.min(Instant::now() + super::SETTLE);
        loop {
            let unanswered = match Self::connect(root, false, by) {
                Ok((live, _)) => return Ok(live),
                Err(e) => e,
            };
            // The socket answers before the writers and initial root
            // are ready. Keep waiting while startup progresses or while it
            // is busy, without waiting out a long --wait on a missing or
            // stopped daemon.
            if unanswered.kind() == io::ErrorKind::WouldBlock || serving::is_busy(&unanswered) {
                by = end.min(Instant::now() + super::SETTLE);
            }
            // Another look would only be cut short, and say less than this one.
            if Instant::now() + serving::AGAIN >= by {
                return Err(unanswered);
            }
            std::thread::sleep(
                std::time::Duration::from_millis(40)
                    .min(by.saturating_duration_since(Instant::now())),
            );
        }
    }
    /// A status call never creates a layout or registers a worktree.
    pub(crate) fn connect(root: &Path, start: bool, end: Instant) -> io::Result<(Self, bool)> {
        let layout = if start {
            Scratch::ensure_live(root)?
        } else {
            Scratch::open_live(root)?
        };
        let owner = if start {
            launch::ensure_live(&layout, end)?
        } else {
            socket::ping(&layout, end)?
        };
        match owner.lifecycle {
            Lifecycle::Starting => return Err(io::ErrorKind::WouldBlock.into()),
            Lifecycle::Stopping => return Err(io::ErrorKind::NotConnected.into()),
            Lifecycle::Ready => (),
        }
        let id = worktree_id_for(root)?;
        let call = |r| {
            serving::answered(end, || {
                socket::call(&layout, &owner, &r, end)
                    .map_err(|e| serving::lost(&layout, &owner, e, end))
            })
        };
        let current = || serving::registration(&call(Request::Stats)?, &owner, &id);
        let mut found = current()?;
        let joined = found.is_some();
        if start && !joined {
            call(Request::Register {
                settings: crate::daemon::settings(root)?,
                replace: None,
            })?;
            found = current()?;
        }
        // Settings that list no runner can end it as soon as it is registered.
        let registration = found.ok_or_else(|| serving::absent(start))?;
        Ok((
            Self {
                layout,
                owner,
                root: root.into(),
                registration,
                ours: start && !joined,
            },
            joined,
        ))
    }

    fn call(&self, end: Instant, op: impl FnOnce(PathBuf, String) -> Request) -> io::Result<Value> {
        let r = op(self.root.clone(), self.registration.clone());
        socket::call(
            &self.layout,
            &self.owner,
            &r,
            end.min(Instant::now() + socket::MAX_WAIT),
        )
        .map_err(|e| serving::lost(&self.layout, &self.owner, e, end))
        .and_then(|reply| reply.map_err(serving::refused))
        .map_err(|e| serving::owned(e, self.ours))
    }
    pub(crate) fn checkpoint(&self, query: Checkpoint, end: Instant) -> io::Result<Value> {
        self.call(end, |root, registration| Request::Checkpoint {
            root,
            registration,
            query,
        })
    }
    /// The read behind one status report. It notes the store's newest run first: what a later
    /// one stored is newer than the answer (032-575).
    pub(crate) fn report(&self, end: Instant) -> io::Result<Value> {
        let newest = squeal_store::read(&self.database()?, StoreKind::Main, newest_run)
            .map_err(io::Error::other)?;
        let mut reply = self.checkpoint(Checkpoint::report(), end)?;
        super::insert(&mut reply, NEWEST_RUN, newest);
        Ok(reply)
    }
    pub(crate) fn status(&self, refresh: bool, end: Instant) -> io::Result<Value> {
        self.call(end, |root, registration| {
            if refresh {
                Request::Refresh {
                    root,
                    registration,
                    files: false,
                }
            } else {
                Request::Status {
                    root,
                    registration,
                    files: false,
                }
            }
        })
        .map(|v| v["observation"].clone())
    }
    pub(super) fn wake(&self, end: Instant, io: &mut crate::Io<'_>) {
        if Instant::now() < end
            && let Err(e) = self.explicit(Explicit::Wake, end)
        {
            let _ = writeln!(io.stderr, "squeal status: remote wake not confirmed: {e}");
        }
    }
    pub(super) fn explicit(&self, action: Explicit, end: Instant) -> io::Result<()> {
        self.call(end, |root, registration| Request::Explicit {
            root,
            registration,
            action,
        })
        .map(drop)
    }
    /// Whether one of these files is still queued or running as it was.
    /// `None` while the daemon's inventory is not ready for any verdict.
    pub(super) fn holding(
        &self,
        revision: i64,
        files: &[(TestFileRef, String)],
        end: Instant,
    ) -> io::Result<Option<bool>> {
        let files = files.to_vec();
        self.call(end, |root, registration| Request::Explicit {
            root,
            registration,
            action: Explicit::Holding { revision, files },
        })
        .map(|v| v["holding"].as_bool())
    }
    pub(super) fn database(&self) -> io::Result<PathBuf> {
        self.layout.database(StoreKind::Main)
    }
    pub(super) fn registrations(&self, id: &str, end: Instant) -> io::Result<Value> {
        let stats = self.call(end, |_, _| Request::Stats)?;
        if launch::registration(&stats, &self.owner.incarnation, id)?.as_ref()
            != Some(&self.registration)
        {
            return Err(io::ErrorKind::NotConnected.into());
        }
        Ok(stats)
    }
    /// Live phases at the observed revision, through bounded detail pages.
    /// A full `files` projection cannot carry a large inventory.
    pub(super) fn phases(&self, obs: &Value, end: Instant) -> io::Result<super::phases::Phases> {
        let revision = obs["revision"].as_i64().ok_or(io::ErrorKind::InvalidData)?;
        let total = obs["fileCount"]
            .as_i64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(io::ErrorKind::InvalidData)?;
        super::phases::collect(revision, total, |offset| {
            if Instant::now() >= end {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let page = self.call(end, |root, registration| Request::Explicit {
                root,
                registration,
                action: Explicit::Page { revision, offset },
            })?;
            if page["registration"] != self.registration.as_str() {
                return Err(io::ErrorKind::NotConnected.into());
            }
            Ok(page)
        })
    }
    pub(super) fn promote(&self, files: Vec<TestFileRef>, end: Instant) -> io::Result<()> {
        let promote_ms = end
            .saturating_duration_since(Instant::now())
            .as_millis()
            .clamp(1, 120000) as u32;
        self.call(end, |root, registration| Request::Run {
            root,
            registration,
            files,
            promote_ms,
        })
        .map(drop)
    }
}
