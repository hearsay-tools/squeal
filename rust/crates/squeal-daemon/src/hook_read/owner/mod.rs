//! One registered worktree, never a lookup by the client's current directory.
mod command;
mod durable;
mod projection;
pub use command::Command;
#[cfg(all(test, feature = "daemon-allocator"))]
pub(super) use durable::closures;
pub(crate) use projection::Opening;

use super::{Moved, Walks};
use crate::{
    consumers::Pin,
    context,
    registration::{Handle, evidence::Evidence},
    scratch::Scratch,
    socket::Settings,
    test_news::{self, Movement, Told},
    writer,
};
use rusqlite::{Error, Result, Transaction};
use squeal_hooks::Process;
use squeal_policy::load_bounded_policy;
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{
    io,
    sync::Arc,
    time::{Duration, Instant},
};

pub struct Owner<'a> {
    scratch: &'a Scratch,
    handle: &'a Handle,
    env: WorktreeEnv,
    stop: Option<std::sync::OnceLock<Arc<Evidence>>>,
    /// Bound for a tool or prompt hook, by `answers`.
    answers: bool,
}

impl<'a> Owner<'a> {
    /// Call on the service's retained handle and settings, outside the registry lock.
    pub fn bind(
        scratch: &'a Scratch,
        handle: &'a Handle,
        s: &Settings,
        registration: &str,
    ) -> io::Result<Self> {
        if registration != handle.incarnation() || !handle.matches(s) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        scratch.validate_root(&s.root)?;
        let env = s.worktree_env(handle.temp())?;
        Ok(Self {
            scratch,
            handle,
            env,
            stop: None,
            answers: false,
        })
    }

    pub fn environment(&self) -> &WorktreeEnv {
        &self.env
    }

    pub(crate) fn handle(&self) -> &Handle {
        self.handle
    }

    /// Pending lanes only. Never used as the input to a fresh projection.
    pub fn inspect(&self, end: Instant) -> io::Result<Evidence> {
        self.scratch.validate_root(self.env.root())?;
        self.handle.hook_status(end)
    }
}

/// The evidence is private: a caller cannot substitute a pending inspection or mutate a key.
pub struct Cut<'a> {
    owner: &'a Owner<'a>,
    evidence: Arc<Evidence>,
    end: Instant,
    /// For the news of a tool hook, before the projection.
    pub(super) allow_foreign_walks: bool,
    /// `Plan::Told`: for a draft that names files, and leaves out the withheld.
    pub(super) told: bool,
}

/// All borrowed from, or verified in, this one main read. The callback must not wait.
pub struct Inputs<'a> {
    pub evidence: &'a Evidence,
    pub external: &'a context::External,
    pub closures: &'a [Option<Vec<squeal_json::JsString>>],
    pub read: test_news::Read,
    pub status: context::Status,
}

/// Only for immediate actions. A receipt instead compares the prior consumer marks.
pub struct Guard {
    handle: Handle,
    evidence: Arc<Evidence>,
    end: Instant,
    worktree: String,
    pub(super) allow_edit_launch: bool,
    allow_foreign_walks: bool,
    tests: test_news::Guard,
    mark: durable::Mark,
}

impl Owner<'_> {
    /// Also available independently for historical reads (without engine evidence).
    pub fn external(
        &self,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        end: Instant,
    ) -> io::Result<context::External> {
        context::External::acquire(
            self.scratch,
            &self.env,
            at,
            process,
            live,
            squeal_keys::volatile::VtPattern::Node24_21,
            end,
        )
    }

    /// Compare the ready publication to disk during a flight instead of
    /// queuing discovery behind it. Still project and recheck the cut.
    pub fn fresh(&self, end: Instant) -> io::Result<Cut<'_>> {
        self.scratch.validate_root(self.env.root())?;
        self.cut(self.handle.fresh(end)?, end)
    }

    // One synchronous fast Stop loop. A tree read or missed End starts
    // another attempt. Never carry the cut into another poll or invocation.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn start_stop_attempt(&mut self) {
        self.stop = Some(Default::default());
    }

    /// The first cut of an attempt, kept for its projection. False when the
    /// engine does not answer and leave `rest` until `end`: it lists, or its
    /// thread is busy. Any other failure stays a failure (032-545).
    ///
    /// The guard compares the publication with the disk after the read. That
    /// is the proof; a comparison here only finds a change sooner. Where one
    /// takes long, two leave no time to tell anything, so `once` takes the
    /// publication as it is (032-549). Slower still, and the last comparison
    /// might not end in time: then ask here, where a miss costs only the
    /// passes. After a hook that ended in the guard's comparison the next one
    /// tells what is recorded, so a failure waits for one hook at most.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn answers(&mut self, end: Instant, rest: Duration, once: bool) -> io::Result<bool> {
        const SLOW: std::ops::Range<Duration> =
            Duration::from_millis(200)..Duration::from_millis(800);
        self.start_stop_attempt();
        self.answers = true;
        if self.handle.late(false) {
            self.handle.live()?;
            return Ok(false);
        }
        let once = once && SLOW.contains(&self.handle.comparison());
        // A listing rarely ends within the hook. Do not wait long for one.
        let ready = self.handle.last().is_ok_and(|o| o.ready);
        let rest = rest + Duration::from_millis(if ready { 0 } else { 300 });
        let by = end.checked_sub(rest).unwrap_or(end);
        let first = if once {
            self.pin_uncompared(by)
        } else {
            self.observe(by).map(|_| ())
        };
        match first {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => {
                self.handle.live()?;
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    /// What the engine has published, compared with the disk now, for a hook
    /// that has already read. None when it has nothing that stands, or no
    /// answer in time for the hook to still print and settle its message.
    #[cfg(feature = "daemon-allocator")]
    pub(super) fn standing(
        &self,
        ext: &context::External,
        end: Instant,
    ) -> io::Result<Option<Evidence>> {
        const ROOM: Duration = Duration::from_millis(300);
        let by = end.checked_sub(ROOM).unwrap_or(end);
        if Instant::now() >= by {
            return Ok(None);
        }
        #[cfg(test)]
        if let Some(run) = crate::registration::BEFORE_CONFIRM.take() {
            run();
        }
        let Ok(now) = self.handle.standing(by) else {
            self.handle.live()?;
            return Ok(None);
        };
        let same = now.registration == self.handle.incarnation()
            && now.worktree == ext.worktree()
            && now.loaded() == ext.policy();
        Ok(same.then_some(now))
    }

    #[cfg(feature = "daemon-allocator")]
    fn pin_uncompared(&self, end: Instant) -> io::Result<()> {
        self.scratch.validate_root(self.env.root())?;
        let cut = self.cut(self.handle.uncompared(end)?, end)?;
        let pin = self.stop.as_ref().ok_or(io::ErrorKind::InvalidData)?;
        pin.set(cut.evidence)
            .map_err(|_| io::ErrorKind::InvalidData.into())
    }

    pub(super) fn observe(&self, end: Instant) -> io::Result<(Cut<'_>, bool)> {
        let Some(pin) = &self.stop else {
            return Ok((self.fresh(end)?, false));
        };
        let evidence = match pin.get() {
            Some(evidence) => evidence.clone(),
            None => {
                let cut = self.fresh(end)?;
                pin.set(cut.evidence.clone())
                    .map_err(|_| io::ErrorKind::InvalidData)?;
                return Ok((cut, true));
            }
        };
        Ok((
            Cut {
                owner: self,
                end,
                evidence,
                allow_foreign_walks: false,
                told: false,
            },
            true,
        ))
    }

    /// Try the existing publication only. None means no stable proof, not a
    /// failed registration. Compare the saved seed inside `Cut::project` and
    /// discard the projection on any error, including the final recheck.
    pub fn published(&self, end: Instant) -> io::Result<Option<Cut<'_>>> {
        #[cfg(test)]
        if let Some(run) = super::BEFORE_FRESH.take() {
            run();
        }
        self.scratch.validate_root(self.env.root())?;
        if Instant::now() >= end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match self.handle.published(end) {
            Ok(e) => self.cut(e, end).map(Some),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                self.handle.live()?;
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn cut(&self, e: Evidence, end: Instant) -> io::Result<Cut<'_>> {
        if !e.fresh || e.registration != self.handle.incarnation() || e.growth.is_none() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Cut {
            owner: self,
            evidence: Arc::new(e),
            end,
            allow_foreign_walks: false,
            told: false,
        })
    }
}

impl Cut<'_> {
    pub fn evidence(&self) -> &Evidence {
        &self.evidence
    }

    /// Acquire presence at the decision boundary, after refresh and before projection.
    pub fn project<T>(
        &self,
        pin: &Pin,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        project: impl FnOnce(&Transaction<'_>, Inputs<'_>) -> Result<T>,
    ) -> io::Result<(T, Guard)> {
        let (value, guard, _) = self.project_with_external(
            pin,
            at,
            process,
            live,
            |_| Ok(()),
            |tx, inputs, ()| project(tx, inputs),
        )?;
        Ok((value, guard))
    }

    /// Run external work (e.g. edit existence) before opening the decision
    /// snapshot. Return that same acquisition for the immediate writer guard.
    pub fn project_with_external<T, P>(
        &self,
        pin: &Pin,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        before: impl FnOnce(&context::External) -> io::Result<P>,
        project: impl FnOnce(&Transaction<'_>, Inputs<'_>, P) -> Result<T>,
    ) -> io::Result<(T, Guard, context::External)> {
        let result = self.prepare_projection(
            pin,
            at,
            process,
            live,
            |ext| Ok((before(ext)?, Walks::Decode)),
            project,
        )?;
        result.1.recheck(self.owner)?;
        Ok(result)
    }

    // Live Step callers confirm after side projections. Standalone callers
    // above still receive an already confirmed projection.
    pub(super) fn prepare_projection<T, P>(
        &self,
        pin: &Pin,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        before: impl FnOnce(&context::External) -> io::Result<(P, Walks)>,
        project: impl FnOnce(&Transaction<'_>, Inputs<'_>, P) -> Result<T>,
    ) -> io::Result<(T, Guard, context::External)> {
        let external = self.owner.external(at, process, live, self.end)?;
        let wt = external.worktree();
        if external.policy() != self.evidence.loaded() || wt != pin.key().identity().worktree_id {
            return Err(io::Error::other("policy or worktree changed"));
        }
        let (prepared, walks) = before(&external)?;
        let projection = self.projection();
        let (value, guard) = writer::snapshot(self.owner.scratch, StoreKind::Main, |tx| {
            projection.read(tx, pin, at, &external, walks, |inputs| {
                project(tx, inputs, prepared)
            })
        })?;
        Ok((value, guard, external))
    }
}

impl Guard {
    /// Repeat before submission if any work intervened. No transaction or service lock held.
    pub fn recheck(&self, owner: &Owner<'_>) -> io::Result<()> {
        self.confirm(owner)?;
        if !writer::snapshot(owner.scratch, StoreKind::Main, |tx| self.revalidate(tx))? {
            return Err(io::Error::other(Moved("durable evidence changed")));
        }
        Ok(())
    }

    /// Outside SQL only. The driver pairs this with revalidate in the same
    /// snapshot as the other main guards, not a series of independent reads.
    pub(crate) fn confirm(&self, owner: &Owner<'_>) -> io::Result<()> {
        projection::confirm(
            owner,
            &self.handle,
            &self.evidence,
            self.end,
            self.allow_edit_launch,
        )
    }

    /// The same look, for a message that names files (032-584).
    pub(super) fn look(
        &self,
        owner: &Owner<'_>,
        told: &Told,
        edit_launch: bool,
    ) -> io::Result<Movement> {
        let after = projection::look(owner, &self.handle, &self.evidence, self.end, |h| {
            h.look(&self.evidence, false, self.end)
        })?;
        after
            .and_then(|after| told.moved(&self.evidence, after, edit_launch))
            .ok_or_else(|| io::Error::other(Moved("engine changed")))
    }

    pub(super) fn evidence(&self) -> &Evidence {
        &self.evidence
    }
    pub(super) fn live(&self) -> bool {
        self.handle.live().is_ok()
    }

    /// Supply to 103 in the writer, alongside caller-specific slot/turn and side guards.
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        Ok(Instant::now() < self.end
            && self.tests.revalidate(tx)?
            && self.revalidate_inventory(tx)?)
    }

    pub(super) fn revalidate_inventory(&self, tx: &Transaction<'_>) -> Result<bool> {
        let same = if self.allow_foreign_walks {
            durable::Mark::same_but_foreign
        } else {
            durable::Mark::same
        };
        Ok(Instant::now() < self.end
            && self.handle.live().is_ok()
            && (self.tests.unchanged(tx)
                || same(
                    &self.mark,
                    &durable::mark(tx, &self.worktree, &self.evidence)?,
                ))
            && Instant::now() < self.end)
    }
}

/// Compare the selected policy after work outside the main read, including
/// for history-only steps without an engine guard.
pub(crate) fn check_policy(
    root: &std::path::Path,
    expected: &squeal_policy::LoadedPolicy,
) -> io::Result<()> {
    // A policy write can precede its watch notification. Keep the same
    // regular file and size requirement as context::External::acquire.
    if &load_bounded_policy(root)? != expected {
        return Err(io::Error::other("policy changed"));
    }
    Ok(())
}
