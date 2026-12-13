//! The same paired live projection in a reader snapshot or the opening Main job.
use super::*;

pub(super) struct Projection {
    handle: Handle,
    evidence: Arc<Evidence>,
    end: Instant,
    adapter: proofs::Adapter,
}

impl Cut<'_> {
    pub(super) fn projection(&self) -> io::Result<Projection> {
        Ok(Projection {
            handle: self.owner.handle.clone(),
            evidence: self.evidence.clone(),
            end: self.end,
            adapter: proofs::Adapter::new(self.evidence())?,
        })
    }
}

pub(super) fn confirm(
    owner: &Owner<'_>,
    handle: &Handle,
    evidence: &Evidence,
    end: Instant,
) -> io::Result<()> {
    if Instant::now() >= end {
        return Err(io::ErrorKind::TimedOut.into());
    }
    handle.live()?;
    let root = owner.env.root();
    owner.scratch.validate_root(root)?;
    check_policy(root, evidence.loaded())?;
    if !owner.handle.confirm(evidence, end)? {
        return Err(io::Error::other("engine changed"));
    }
    Ok(())
}

impl Projection {
    pub(super) fn read<T>(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        at: i64,
        external: &context::External,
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
        let (mark, closures) = durable::load(tx, wt, &self.evidence)?;
        self.adapter
            .with(&self.evidence, wt, &closures, |tests, fresh| {
                let read = test_news::read(tx, pin, at, Some(test_news::Proof { ..tests }))?;
                let status = external.status(tx, pin, Some(fresh))?;
                let guard = Guard {
                    handle: self.handle.clone(),
                    evidence: self.evidence.clone(),
                    end: self.end,
                    worktree: wt.into(),
                    tests: read.guard().clone(),
                    mark,
                };
                let value = project(Inputs {
                    evidence: &self.evidence,
                    external,
                    tests,
                    fresh,
                    read,
                    status,
                })?;
                Ok((value, guard))
            })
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
        let projection = self.projection()?;
        let mark = writer::snapshot(self.owner.scratch, StoreKind::Main, |tx| {
            durable::mark(tx, external.worktree(), &self.evidence)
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
        confirm(owner, &p.handle, &p.evidence, p.end)
    }

    pub(crate) fn read<T>(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        at: i64,
        external: &context::External,
        project: impl FnOnce(Inputs<'_>) -> Result<T>,
    ) -> Result<T> {
        let (value, guard) = self.projection.read(tx, pin, at, external, project)?;
        if guard.mark != self.mark || guard.handle.live().is_err() {
            return Err(Error::InvalidQuery);
        }
        Ok(value)
    }
}
