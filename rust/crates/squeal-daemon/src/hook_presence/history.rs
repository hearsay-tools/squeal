//! The owner has proved absence for *this* root. Not a client fallback.
use super::{Decision, Ensure, LegacyChange, MainGuard, Reading};
use crate::{context::Presence, launch::ServerGuard, scratch::Scratch, socket, writer};
use squeal_json::MAX_SAFE_INTEGER;
use squeal_presence::Down;
use squeal_store::StoreKind;
use std::{
    io,
    os::unix::fs::MetadataExt,
    path::Path,
    time::{Duration, Instant},
};

type Check<'a> = dyn Fn(&Scratch, &Path) -> io::Result<()> + 'a;

enum Owner<'a> {
    Private(&'a ServerGuard),
    Peer(&'a Check<'a>),
}

struct Source<'a> {
    scratch: &'a Scratch,
    root: &'a Path,
    owner: Owner<'a>,
    end: Instant,
}

impl Source<'_> {
    fn check(&self) -> io::Result<()> {
        if Instant::now() >= self.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.scratch.validate_root(self.root)?;
        match self.owner {
            Owner::Peer(check) => check(self.scratch, self.root)?,
            Owner::Private(guard) => {
                let expected = self.scratch.lifetime_lock()?.symlink_metadata()?;
                let actual = guard.lifetime_file().metadata()?;
                if (expected.dev(), expected.ino()) != (actual.dev(), actual.ino()) {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                guard.lifetime_file().try_lock()?;
                match socket::ping(
                    self.scratch,
                    self.end.min(Instant::now() + Duration::from_millis(100)),
                ) {
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                        ) => {}
                    Err(e) => return Err(e),
                    Ok(_) => return Err(io::ErrorKind::AddrInUse.into()),
                }
            }
        }
        if Instant::now() >= self.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(())
    }

    fn read(&self, at: i64) -> io::Result<Reading> {
        self.check()?;
        let read = Reading::validated(self.scratch, self.root, at, self.end)?;
        self.check()?;
        Ok(read)
    }
}

impl Reading {
    pub(super) fn validated(
        scratch: &Scratch,
        root: &Path,
        at: i64,
        end: Instant,
    ) -> io::Result<Self> {
        let read = Self::read(scratch, root, at, end)?;
        read.validate(scratch, root, at)?;
        Ok(read)
    }

    fn validate(&self, scratch: &Scratch, root: &Path, at: i64) -> io::Result<()> {
        if self.state.unsupported || self.state.beat.is_some_and(|t| !(0..=at).contains(&t)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let Some(row) = &self.state.row else {
            return Ok(());
        };
        let lock = scratch.lifetime_lock()?;
        let common = lock.ancestors().nth(2).ok_or(io::ErrorKind::InvalidData)?;
        if common.to_str() != Some(&row.common)
            || row.main != i64::from(common == root.join(".git"))
            || !(0..=MAX_SAFE_INTEGER).contains(&row.registered)
            || row.started.is_some() != row.version.is_some()
            || row
                .started
                .is_some_and(|t| t < 0 || self.state.beat.is_none_or(|b| b < t))
            || row
                .version
                .as_ref()
                .is_some_and(|v| v.is_empty() || v.contains('\0'))
            || row.socket.is_some() != row.interval.is_some()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if let Some(socket) = &row.socket
            && (scratch.socket()?.to_str() != Some(socket)
                || row.started.is_none()
                || row.interval.is_none_or(|ms| ms > MAX_SAFE_INTEGER))
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    fn down(&self, at: i64) -> io::Result<Down> {
        // A stored fresh beat says not to launch. It cannot supply a live
        // engine, a scan or an outage. Only the pinned live path can answer.
        if self.state.fresh {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut down = Down {
            since: self.state.beat,
            ..Down::default()
        };
        if self.state.row.as_ref().is_some_and(|r| r.socket.is_some()) {
            let beat = self.state.beat.ok_or(io::ErrorKind::InvalidData)?;
            down.heartbeat_late = Some((at - beat) as f64);
        }
        Ok(down)
    }
}

/// One pinned history observation. Drop before releasing ownership. After a
/// wait recheck the same pin and evidence; never transfer it to another owner.
pub struct History<'a> {
    source: Source<'a>,
    at: i64,
    read: Reading,
}

impl<'a> History<'a> {
    /// A disposable Slow scheduling hint, not proof of absence. No owner,
    /// mutation guard or authority to install the result of a policy poll.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn slow_hint(
        scratch: &Scratch,
        root: &Path,
        at: i64,
        end: Instant,
    ) -> io::Result<Presence> {
        let read = Reading::validated(scratch, root, at, end)?;
        read.decision()
            .after(at, Ensure::Skipped, read.down(at)?, None)
    }

    /// After an absent endpoint and exclusive acquisition. Never launch, fork,
    /// or wait for Git with this guard. Keep it through writer shutdown.
    pub fn private(
        scratch: &'a Scratch,
        root: &'a Path,
        guard: &'a ServerGuard,
        at: i64,
        end: Instant,
    ) -> io::Result<Self> {
        Self::observe(
            Source {
                scratch,
                root,
                owner: Owner::Private(guard),
                end,
            },
            at,
        )
    }

    /// Owner-only. `check` must verify this exact clone, literal root, live
    /// owner and original inactive-root admission epoch, including retirement
    /// and shutdown. An empty Stats lookup or a greeting is not a fence.
    pub fn peer(
        scratch: &'a Scratch,
        root: &'a Path,
        check: &'a Check<'a>,
        at: i64,
        end: Instant,
    ) -> io::Result<Self> {
        Self::observe(
            Source {
                scratch,
                root,
                owner: Owner::Peer(check),
                end,
            },
            at,
        )
    }

    fn observe(source: Source<'a>, at: i64) -> io::Result<Self> {
        let read = source.read(at)?;
        Ok(Self { source, at, read })
    }

    /// Raw request/heartbeat, without the consumer's told-start grace. This
    /// never runs Git or authorizes launch. Run 130 preflight separately.
    pub fn decision(&self) -> Decision {
        self.read.decision()
    }

    /// For registration before ensure only. Not a running start.
    pub fn seed(&self) -> io::Result<Presence> {
        self.recheck(self.at)?;
        self.decision().seed(self.at, self.read.down(self.at)?)
    }

    fn reread(&self, now: i64) -> io::Result<Reading> {
        if now < self.at {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let latest = self.source.read(now)?;
        if !self.read.same(&latest)? {
            return Err(io::Error::other("history presence changed"));
        }
        Ok(latest)
    }

    /// Outside SQL, after projection and before any dependent submission.
    pub fn recheck(&self, now: i64) -> io::Result<()> {
        self.reread(now).map(drop)
    }

    /// Supply the time of the independent edit read and a *confirmed* ensure
    /// outcome. A transport failure is never `Unavailable`. Only a paid tool
    /// boundary with a possible edit may pass `paid_edit = true`.
    pub fn after(&self, now: i64, ensured: Ensure, paid_edit: bool) -> io::Result<Presence> {
        let latest = self.reread(now)?;
        let edit = if paid_edit && ensured == Ensure::Unavailable {
            Some(latest.down(now)?)
        } else {
            None
        };
        self.decision()
            .after(self.at, ensured, self.read.down(self.at)?, edit)
    }

    /// Capture the SQL portion of the observation for a guarded immediate job.
    pub fn main_guard(&self) -> io::Result<MainGuard> {
        Ok(MainGuard {
            db: self.source.scratch.database(StoreKind::Main)?,
            root: self
                .source
                .root
                .to_str()
                .ok_or(io::ErrorKind::InvalidInput)?
                .into(),
            at: self.at,
            prior: self.read.state.clone(),
        })
    }

    /// 130 callback, after Git. Hold the owner's mutation admission through
    /// submission. Fence/drain accepted jobs on loss. Never retry a failure.
    pub fn commit_legacy(
        self,
        mut change: LegacyChange,
        main: &writer::Writer,
    ) -> io::Result<bool> {
        if self.source.root.to_str() != Some(&change.root)
            || self.source.scratch.database(StoreKind::Main)? != change.db
            || self.read.state != change.prior
            || self.read.file.is_some() != change.shadow
            || self.decision() != (Decision::Stopped { until_start: false })
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let by = change.deadline.min(self.source.end);
        change.deadline = by;
        self.recheck(self.at)?;
        if Instant::now() >= by {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut ticket = main
            .submit(change.job())
            .map_err(|_| io::Error::other("legacy write refused"))?;
        loop {
            match ticket.poll() {
                Some(writer::Completion::Committed(changed)) => {
                    self.source.check()?;
                    if Instant::now() >= by {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                    return Ok(changed);
                }
                Some(
                    writer::Completion::Ambiguous(e)
                    | writer::Completion::RolledBack { error: e, .. },
                ) => return Err(e),
                None => {
                    let left = by.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                    std::thread::sleep(left.min(Duration::from_millis(1)));
                }
            }
        }
    }
}
