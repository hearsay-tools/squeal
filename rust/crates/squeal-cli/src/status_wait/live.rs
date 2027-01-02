//! All calls after discovery name both the clone incarnation and the root's registration.
mod warmup;
use super::wake;
use crate::{remote::owner::unlocked, serving};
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
    sync::{
        Mutex,
        mpsc::{self, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

pub(crate) struct Live {
    layout: Scratch,
    owner: Pong,
    root: PathBuf,
    registration: String,
    /// This command registered it.
    ours: bool,
    /// The last comparison at rest, which the reads after it name.
    rest: Mutex<Option<i64>>,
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

/// The proofs that no daemon serves this worktree: nothing listens, or the one
/// that does says that it stops or that it has no work here. One of another
/// version cannot serve this command. Every other error says nothing about it.
pub(super) fn gone(e: &io::Error) -> bool {
    use io::ErrorKind::*;
    matches!(e.kind(), NotFound | ConnectionRefused | NotConnected)
        || serving::is_full(e)
        || socket::OtherVersion::of(e).is_some()
}

/// The daemon is only starting, or only its work on this worktree is.
pub(super) fn starting(e: &io::Error) -> bool {
    use io::ErrorKind::*;
    !gone(e) && matches!(e.kind(), WouldBlock | InvalidData)
}

pub(super) fn listens(root: &Path) -> bool {
    Scratch::open_live(root).is_ok_and(|s| socket::listens(&s))
}

/// Whether a live daemon serves this worktree, after a question that failed
/// with `e` (032-1022). A daemon under load closes a connection at the limit
/// just as one that ends does, so the error alone cannot tell: look once more.
pub(super) fn lives(root: &Path, e: &io::Error) -> bool {
    if gone(e) || !listens(root) {
        return false;
    }
    match Live::connect(root, false, Instant::now() + LOOK) {
        Ok(_) => true,
        Err(e) => !gone(&e) && listens(root),
    }
}
/// How long a wait stays for a daemon that `passing` tells of. One in another
/// runtime directory looks the same, and never listens here.
const PASSING: Duration = Duration::from_secs(10);

/// Whether a daemon is about to come or to leave, after a look that found none
/// (`e`). Each holds its lock from before its program begins until it has ended,
/// and listens only in between. One that serves no worktree here listens too, so
/// it is not meant (032-1388).
fn passing(root: &Path, e: &io::Error, listening: bool) -> bool {
    use io::ErrorKind::*;
    let Ok(layout) = Scratch::open_live(root) else {
        return false;
    };
    let absent = match e.kind() {
        NotConnected => true,
        NotFound | ConnectionRefused => !listening,
        _ => false,
    };
    absent && matches!(unlocked(layout.lifetime_lock()), Ok(false))
}

/// A daemon that can prove that it does not serve this worktree does so at once.
const LOOK: Duration = Duration::from_millis(100);

/// So long a wait looks for a daemon that nothing tells of, as the stable
/// release does: the next one can begin only now (032-1388).
const NONE: Duration = Duration::from_millis(1200);

/// Between two looks for the note of a sleeping remote: the first, and the longest.
const PAUSE: Duration = Duration::from_millis(50);
const PAUSES: Duration = Duration::from_secs(1);

fn told_wake(woken: io::Result<()>, io: &mut crate::Io<'_>) {
    if let Err(e) = woken {
        let _ = writeln!(io.stderr, "squeal status: remote wake not confirmed: {e}");
    }
}

impl Live {
    pub(super) fn discover(root: &Path, end: Instant) -> io::Result<Self> {
        let began = Instant::now();
        let mut by = end.min(began + NONE);
        let mut listened = true;
        loop {
            // Nothing is given up on what was seen before a pause: the look
            // after the last one has time of its own, and decides.
            let last = Instant::now() + serving::AGAIN >= by;
            let look = end.min(by.max(Instant::now() + LOOK));
            let unanswered = match Self::observe(root, look) {
                Ok((live, _)) => return Ok(live),
                Err(e) if serving::is_full(&e) => return Err(e),
                Err(e) => e,
            };
            // One that has just begun to listen registers this worktree next.
            let listening = listens(root);
            let came = !std::mem::replace(&mut listened, listening) && listening;
            // The socket answers before the writers and initial root
            // are ready. Keep waiting while a daemon is there, without
            // waiting out a long --wait on a missing or stopped daemon.
            if !gone(&unanswered)
                || came
                || (began.elapsed() < PASSING && passing(root, &unanswered, listening))
            {
                by = by.max(end.min(Instant::now() + super::SETTLE));
            } else if last {
                return Err(unanswered);
            }
            std::thread::sleep(
                Duration::from_millis(40).min(by.saturating_duration_since(Instant::now())),
            );
            // Another look would only be cut short, and say less than this one:
            // the time that ran out is then no sign that a daemon is there.
            if Instant::now() + serving::AGAIN >= end {
                return Err(unanswered);
            }
        }
    }
    /// A plain presence probe never resumes a registration.
    pub(crate) fn connect(root: &Path, start: bool, end: Instant) -> io::Result<(Self, bool)> {
        Self::open(root, start, false, end)
    }
    /// Only a running clone can resume a worktree whose disk comparison is owed.
    pub(super) fn observe(root: &Path, end: Instant) -> io::Result<(Self, bool)> {
        Self::open(root, false, true, end)
    }
    fn open(root: &Path, start: bool, resume: bool, end: Instant) -> io::Result<(Self, bool)> {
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
        let stats = call(if resume {
            Request::Locate(root.into())
        } else {
            Request::Stats
        })?;
        if resume
            && matches!(
                launch::registration_state(&stats, &owner.incarnation, &id),
                Ok(launch::Registration::Retiring(_))
            )
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut found = serving::registration(&stats, &owner, &id)?;
        if resume && found.is_none() && super::look::unlooked(root) {
            match call(Request::Resume {
                settings: crate::daemon::settings(root)?,
            }) {
                Ok(_) => found = serving::registration(&call(Request::Stats)?, &owner, &id)?,
                Err(e) if serving::is_full(&e) => return Err(e),
                Err(_) => return Err(serving::absent(false)),
            }
        }
        if !start && found.is_none() && stats["full"].as_bool() == Some(true) {
            return Err(serving::refused(socket::Refusal::Full));
        }
        let joined = found.is_some();
        if start && !joined {
            call(Request::Register {
                settings: crate::daemon::settings(root)?,
                replace: None,
            })?;
            found = serving::registration(&call(Request::Stats)?, &owner, &id)?;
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
                rest: Mutex::default(),
            },
            joined,
        ))
    }

    fn rest(&self) -> Option<i64> {
        *self.rest.lock().unwrap()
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
    pub(crate) fn checkpoint(&self, mut query: Checkpoint, end: Instant) -> io::Result<Value> {
        query.rest = self.rest();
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
        if refresh {
            return self.refresh(false, end);
        }
        self.call(end, |root, registration| Request::Status {
            root,
            registration,
            files: false,
        })
        .map(|v| v["observation"].clone())
    }
    /// The look of a status that names its files. One at rest is compared, and
    /// so is each look after it: only then no host has to open (032-1264).
    /// With `names`, all of them files: an answer for these test files alone can
    /// come before the whole list. It is `named` in what this returns (032-1362).
    /// `waits`: for their results too, so they start first (032-1377).
    pub(super) fn look(
        &self,
        refresh: bool,
        (names, waits): (&[String], bool),
        end: Instant,
    ) -> io::Result<Value> {
        if self.rest.lock().unwrap().take().is_none() && !refresh {
            return self.status(false, end);
        }
        let seen = if names.is_empty() {
            self.refresh(true, end)?
        } else {
            let (mut seen, files) = self.ask_named(names, waits, end)?;
            // Of a whole list `named` asks this, after the store was read.
            if !super::yes(&seen["ready"]) && !files.is_null() {
                super::insert(&mut seen, "named", files);
            }
            seen
        };
        *self.rest.lock().unwrap() = seen["rest"].as_i64();
        Ok(seen)
    }
    /// Whether the daemon has a whole list by then. This reads only what it last told.
    pub(super) fn lists(&self, end: Instant) -> bool {
        use super::own_proof::AGAIN;
        loop {
            match self.status(false, end) {
                Ok(seen) if super::own_proof::stopped(&seen) => return false,
                Ok(seen) if super::yes(&seen["ready"]) => return true,
                Ok(_) if Instant::now() + AGAIN < end => std::thread::sleep(AGAIN),
                _ => return false,
            }
        }
    }
    /// What the daemon says of these test files, once it has compared everything
    /// that it lists with the disk. They are `named` in what this returns, if it
    /// says anything of them (032-1395).
    pub(super) fn named(&self, names: &[String], end: Instant) -> io::Result<Value> {
        let reply = self.call(end, |root, registration| Request::Last {
            root,
            registration,
            names: names.to_vec(),
        })?;
        let mut seen = reply["observation"].clone();
        super::insert(&mut seen, "named", reply["files"].clone());
        Ok(seen)
    }
    fn ask_named(&self, names: &[String], waits: bool, end: Instant) -> io::Result<(Value, Value)> {
        let reply = self.call(end, |root, registration| Request::Look {
            root,
            registration,
            names: names.to_vec(),
            waits,
        })?;
        Ok((reply["observation"].clone(), reply["files"].clone()))
    }
    fn refresh(&self, rest: bool, end: Instant) -> io::Result<Value> {
        self.call(end, |root, registration| Request::Refresh {
            root,
            registration,
            files: false,
            rest,
        })
        .map(|v| v["observation"].clone())
    }
    pub(super) fn wake(&self, end: Instant, io: &mut crate::Io<'_>) {
        if Instant::now() < end {
            told_wake(self.explicit(Explicit::Wake(None), end), io);
        }
    }
    /// Runs `look`, which waits for the daemon's list. A daemon can note that its
    /// remote sleeps after the last look for that, and then it lists nothing until
    /// it is woken. So the note is read meanwhile, and the remote is woken once
    /// (032-1439). True if this woke it.
    pub(super) fn waking<T>(
        &self,
        store: &super::Store,
        end: Instant,
        io: &mut crate::Io<'_>,
        look: impl FnOnce() -> T,
    ) -> (T, bool) {
        let (over, ended) = mpsc::channel::<()>();
        std::thread::scope(|s| {
            let woken = s.spawn(move || {
                let mut pause = PAUSE;
                while ended.recv_timeout(pause) == Err(RecvTimeoutError::Timeout) {
                    if wake::remote(store, end) == Some(wake::Remote::Dormant) {
                        // The caller asks again for what only a list can tell.
                        return wake::relevant(&self.root, store, end)
                            .then(|| self.explicit(Explicit::Wake(None), end));
                    }
                    pause = (pause * 2).min(PAUSES);
                }
                None
            });
            let seen = look();
            drop(over);
            let woken = woken.join().unwrap();
            let woke = woken.is_some();
            told_wake(woken.unwrap_or(Ok(())), io);
            (seen, woke)
        })
    }
    pub(super) fn explicit(&self, action: Explicit, end: Instant) -> io::Result<()> {
        self.call(end, |root, registration| Request::Explicit {
            root,
            registration,
            action,
        })
        .map(drop)
    }
    /// Whether files without a result are being listed again, as the store has
    /// one that they can take (032-1024).
    pub(super) fn take_stored(&self, end: Instant) -> io::Result<bool> {
        let reply = self.call(end, |root, registration| Request::Explicit {
            root,
            registration,
            action: Explicit::Stored,
        })?;
        reply["listing"]
            .as_bool()
            .ok_or(io::ErrorKind::InvalidData.into())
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
    pub(super) fn phases(
        &self,
        obs: &Value,
        confirmed: Option<i64>,
        end: Instant,
    ) -> io::Result<super::phases::Phases> {
        self.pages(obs, confirmed, true, end)
    }
    /// `ready`: each page has to be of a confirmed list.
    fn pages(
        &self,
        obs: &Value,
        confirmed: Option<i64>,
        ready: bool,
        end: Instant,
    ) -> io::Result<super::phases::Phases> {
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
                action: Explicit::Page {
                    revision,
                    offset,
                    rest: self.rest(),
                },
            })?;
            if page["registration"] != self.registration.as_str() {
                return Err(io::ErrorKind::NotConnected.into());
            }
            // HEAD can change without a revision. A page from before the
            // confirmed look cannot say that the commit selected nothing.
            if page["withdrawals"].as_i64() < confirmed.max(obs["withdrawals"].as_i64())
                || ready && page["observation"]["ready"].as_bool() != Some(true)
            {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            Ok(page)
        })
    }
    /// The queue beside a run whose list the daemon could not confirm in time. It
    /// only shows that a file runs or waits, and proves no result (032-1333).
    pub(super) fn beside_a_run(&self, end: Instant) -> io::Result<super::phases::Phases> {
        self.pages(&self.status(false, end)?, None, false, end)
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
