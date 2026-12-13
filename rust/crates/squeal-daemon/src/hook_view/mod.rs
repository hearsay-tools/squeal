//! One registered worktree, never a lookup by the client's current directory.
mod command;
mod durable;
mod proofs;
pub use command::Command;

use crate::{
    consumers::Pin,
    context,
    registration::{Handle, evidence::Evidence},
    scratch::Scratch,
    socket::Settings,
    test_news, writer,
};
use rusqlite::{Error, Result, Transaction};
use squeal_hooks::Process;
use squeal_policy::{POLICY_FILE, load_policy};
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{io, sync::Arc, time::Instant};

pub struct Owner<'a> {
    scratch: &'a Scratch,
    handle: &'a Handle,
    env: WorktreeEnv,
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
        let env = WorktreeEnv::new(
            s.root.clone(),
            handle.temp().into(),
            s.home.clone(),
            s.git.clone(),
            Some(s.node.clone()),
            s.env.clone(),
        )?;
        Ok(Self {
            scratch,
            handle,
            env,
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
}

/// All borrowed from, or verified in, this one main read. The callback must not wait.
pub struct Inputs<'a> {
    pub evidence: &'a Evidence,
    pub external: &'a context::External,
    pub tests: test_news::Proof<'a>,
    pub fresh: &'a context::Fresh<'a>,
    pub read: test_news::Read,
    pub status: context::Status,
}

/// Only for immediate actions. A receipt instead compares the prior consumer marks.
pub struct Guard {
    handle: Handle,
    evidence: Arc<Evidence>,
    end: Instant,
    worktree: String,
    tests: test_news::Guard,
    mark: durable::Mark,
}

impl Owner<'_> {
    /// Also available independently for historical reads (both proofs absent).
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

    pub fn refresh(&self, end: Instant) -> io::Result<Cut<'_>> {
        self.scratch.validate_root(self.env.root())?;
        self.cut(self.handle.evidence(end)?, end)
    }

    /// Like refresh, but compare the ready publication to disk during a flight
    /// instead of queuing discovery behind it. Still project and recheck the cut.
    pub fn fresh(&self, end: Instant) -> io::Result<Cut<'_>> {
        self.scratch.validate_root(self.env.root())?;
        self.cut(self.handle.fresh(end)?, end)
    }

    /// Try the existing publication only. None means no stable proof, not a
    /// failed registration. Compare the saved seed inside `Cut::project` and
    /// discard the projection on any error, including the final recheck.
    pub fn published(&self, end: Instant) -> io::Result<Option<Cut<'_>>> {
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
        let external = self.owner.external(at, process, live, self.end)?;
        let wt = external.worktree();
        if external.policy() != self.evidence.loaded() || wt != pin.key().identity().worktree_id {
            return Err(io::Error::other("policy or worktree changed"));
        }
        let prepared = before(&external)?;
        let adapter = proofs::Adapter::new(self.evidence())?;
        let (value, guard) = writer::snapshot(self.owner.scratch, StoreKind::Main, |tx| {
            if Instant::now() >= self.end || !pin.current(tx)? {
                return Err(Error::InvalidQuery);
            }
            let (mark, closures) = durable::load(tx, wt, &self.evidence)?;
            adapter.with(wt, &closures, |tests, fresh| {
                let read = test_news::read(tx, pin, at, Some(test_news::Proof { ..tests }))?;
                let status = external.status(tx, pin, Some(fresh))?;
                let guard = Guard {
                    handle: self.owner.handle.clone(),
                    evidence: self.evidence.clone(),
                    end: self.end,
                    worktree: wt.into(),
                    tests: read.guard().clone(),
                    mark,
                };
                let value = project(
                    tx,
                    Inputs {
                        evidence: self.evidence(),
                        external: &external,
                        tests,
                        fresh,
                        read,
                        status,
                    },
                    prepared,
                )?;
                Ok((value, guard))
            })
        })?;
        guard.recheck(self.owner)?;
        Ok((value, guard, external))
    }
}

impl Guard {
    /// Repeat before submission if any work intervened. No transaction or service lock held.
    pub fn recheck(&self, owner: &Owner<'_>) -> io::Result<()> {
        self.confirm(owner)?;
        if !writer::snapshot(owner.scratch, StoreKind::Main, |tx| self.revalidate(tx))? {
            return Err(io::Error::other("durable evidence changed"));
        }
        Ok(())
    }

    /// Outside SQL only. The driver pairs this with revalidate in the same
    /// snapshot as the other main guards, not a series of independent reads.
    pub(crate) fn confirm(&self, owner: &Owner<'_>) -> io::Result<()> {
        if Instant::now() >= self.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.handle.live()?;
        let root = owner.env.root();
        owner.scratch.validate_root(root)?;
        check_policy(root, self.evidence.loaded())?;
        if !owner.handle.confirm(&self.evidence, self.end)? {
            return Err(io::Error::other("engine changed"));
        }
        Ok(())
    }
    /// Supply to 103 in the writer, alongside caller-specific slot/turn and side guards.
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        Ok(Instant::now() < self.end
            && self.handle.live().is_ok()
            && self.tests.revalidate(tx)?
            && durable::mark(tx, &self.worktree, &self.evidence)? == self.mark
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
    match root.join(POLICY_FILE).symlink_metadata() {
        Ok(m) if m.is_file() && m.len() <= 1 << 20 => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    }
    if &load_policy(root) != expected {
        return Err(io::Error::other("policy changed"));
    }
    Ok(())
}
