//! The same live projection in a reader snapshot or the opening Main job.
use super::*;
use std::cell::Cell;

pub(super) struct Projection {
    handle: Handle,
    evidence: Arc<Evidence>,
    end: Instant,
    allow_foreign_walks: bool,
    told: bool,
}

impl Cut<'_> {
    pub(super) fn projection(&self) -> Projection {
        Projection {
            handle: self.owner.handle.clone(),
            evidence: self.evidence.clone(),
            end: self.end,
            allow_foreign_walks: self.allow_foreign_walks,
            told: self.told,
        }
    }
}

pub(super) fn confirm(
    owner: &Owner<'_>,
    handle: &Handle,
    evidence: &Evidence,
    end: Instant,
    allow_edit_launch: bool,
) -> io::Result<()> {
    if !look(owner, handle, evidence, end, |h, end| {
        h.compare(evidence, end, allow_edit_launch)
    })? {
        return Err(io::Error::other(Moved("engine changed")));
    }
    Ok(())
}

/// The last comparison with the disk, with the checks that belong to it.
pub(super) fn look<T>(
    owner: &Owner<'_>,
    handle: &Handle,
    evidence: &Evidence,
    end: Instant,
    compare: impl FnOnce(&Handle, Instant) -> io::Result<T>,
) -> io::Result<T> {
    if Instant::now() >= end {
        return Err(io::ErrorKind::TimedOut.into());
    }
    handle.live()?;
    let root = owner.env.root();
    owner.scratch.validate_root(root)?;
    check_policy(root, evidence.loaded())?;
    #[cfg(test)]
    if let Some(run) = crate::registration::BEFORE_CONFIRM.take() {
        run();
    }
    let by = owner.look_until(end);
    let seen = compare(owner.handle, by);
    #[cfg(feature = "daemon-allocator")]
    match seen.as_ref().err().map(|e| e.kind()) {
        Some(io::ErrorKind::TimedOut) if owner.answers && by == end => {
            owner.handle.late(true);
        }
        Some(io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => {
            owner.found_a_change();
        }
        _ => (),
    }
    seen
}

impl Projection {
    pub(super) fn read<T>(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        at: i64,
        external: &context::External,
        walks: Walks,
        project: impl FnOnce(Inputs<'_>) -> Result<T>,
    ) -> Result<(T, Guard)> {
        let wt = external.worktree();
        if Instant::now() >= self.end
            || self.handle.live().is_err()
            || external.policy() != self.evidence.loaded()
            || wt != pin.key().identity().worktree_id
            || !pin.current(tx)?
        {
            return Err(Error::InvalidQuery);
        }
        let (mut mark, closures) = durable::load(tx, wt, &self.evidence, walks)?;
        // Outcomes and keys that contradict the publication: a run or a peer
        // committed after it. A lasting contradiction still refuses.
        let marked = self.allow_foreign_walks;
        let read = if self.told {
            test_news::cache::told(tx, pin, at, Some(&self.evidence), marked)
        } else {
            test_news::cache::live(tx, pin, at, &self.evidence, marked)
        };
        let read = read.map_err(|e| match e {
            Error::InvalidQuery => Moved::sql("results changed"),
            e => e,
        })?;
        if !read.withheld().is_empty() && !self.told {
            return Err(Moved::sql("results changed"));
        }
        if marked {
            // No digest has the lists of the failing files (`Budget::walk`).
            mark.read(tx, wt, read.listed().iter())?;
        }
        let status = external.status(tx, pin, Some(&self.evidence))?;
        let (tests, lists) = (read.guard().clone(), Cell::new(false));
        let value = project(Inputs {
            evidence: &self.evidence,
            external,
            closures: &closures,
            read,
            status,
            lists: &lists,
        })?;
        if lists.get() {
            mark.read_all(tx, wt, &self.evidence)?;
        }
        let guard = Guard {
            handle: self.handle.clone(),
            evidence: self.evidence.clone(),
            end: self.end,
            worktree: wt.into(),
            allow_edit_launch: false,
            allow_foreign_walks: self.allow_foreign_walks,
            tests,
            mark,
        };
        Ok((value, guard))
    }
}

/// Pinless until Main opens the consumer. Bind the durable walk and ledger
/// nonce across preparation, including withdrawal without a revision change.
pub(crate) struct Opening {
    projection: Projection,
    mark: durable::Mark,
}

impl Cut<'_> {
    pub(crate) fn opening(&self, external: &context::External) -> io::Result<Opening> {
        if external.policy() != self.evidence.loaded() {
            return Err(io::Error::other("policy changed"));
        }
        let projection = self.projection();
        let mark = writer::snapshot(self.owner.scratch, StoreKind::Main, |tx| {
            // What confirms the registration reads all lists.
            durable::whole(tx, external.worktree(), &self.evidence)
        })?;
        Ok(Opening { projection, mark })
    }
}

impl Opening {
    pub(crate) fn live(&self) -> bool {
        self.projection.handle.live().is_ok()
    }

    pub(crate) fn confirm(&self, owner: &Owner<'_>) -> io::Result<()> {
        let p = &self.projection;
        confirm(owner, &p.handle, &p.evidence, p.end, false)
    }

    pub(crate) fn read<T>(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        at: i64,
        external: &context::External,
        project: impl FnOnce(Inputs<'_>) -> Result<T>,
    ) -> Result<T> {
        let (value, guard) = self
            .projection
            .read(tx, pin, at, external, Walks::Decode, project)?;
        if guard.handle.live().is_err() {
            return Err(Error::InvalidQuery);
        }
        if !self.mark.same(&guard.mark) {
            return Err(Moved::sql("inventory changed"));
        }
        Ok(value)
    }
}
