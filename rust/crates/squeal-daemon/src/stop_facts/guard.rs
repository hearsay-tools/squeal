use super::*;
use crate::consumers::{Key, Slot};
use squeal_store::{
    Snapshot, StoreKind,
    repos::{self, Registration},
};

fn registration(tx: &Transaction<'_>, key: &Key) -> Result<Option<Registration>> {
    // Distinguish an unreadable registration from no registration, including after expiry.
    if key.registration(tx)?.is_none() {
        return Ok(None);
    }
    let r = repos::registration(&Snapshot::borrowed(tx, StoreKind::Main), key.identity())
        .map_err(store)?
        .ok_or(Error::InvalidQuery)?;
    if r.gaps.len() > 4096
        || std::iter::once(r.since)
            .chain(r.scanned)
            .chain(r.gaps.iter().flat_map(|&(a, b)| [a, b]))
            .any(|n| n.fract() != 0. || !(0.0..=squeal_json::MAX_SAFE_INTEGER as f64).contains(&n))
    {
        return Err(Error::InvalidQuery);
    }
    Ok(Some(r))
}
fn store(e: squeal_store::StoreError) -> Error {
    match e {
        squeal_store::StoreError::Sqlite { source, .. } => source,
        _ => Error::InvalidQuery,
    }
}
/// Registration for code and lint only. Include a subsequent start scan at
/// registration and at every return from a parked interval, never at its start.
pub fn code_seen_up_to(tx: &Transaction<'_>, key: &Key) -> Result<Option<Registration>> {
    adjusted(tx, key, registration(tx, key)?)
}
fn adjusted(
    tx: &Transaction<'_>,
    key: &Key,
    raw: Option<Registration>,
) -> Result<Option<Registration>> {
    let Some(mut r) = raw else {
        return Ok(None);
    };
    if r.scanned.is_none() {
        let mut q = tx.prepare(
            "SELECT EXISTS(SELECT 1 FROM revisions
             WHERE worktree_id=? AND number=? AND trigger='start')",
        )?;
        for n in std::iter::once(&mut r.since).chain(r.gaps.iter_mut().map(|(_, b)| b)) {
            if q.query_row((&key.identity().worktree_id, *n as i64 + 1), |r| {
                r.get::<_, bool>(0)
            })? {
                *n += 1.;
            }
        }
    }
    Ok(Some(r))
}

/// The durable part of an *immediate* effect, never a held report vote.
pub struct Guard {
    pub(super) pin: Pin,
    tests: test_news::Guard,
    slots: Vec<(Slot, Option<Value>)>,
    pub(super) registration: Option<Registration>,
    pub(super) bound: Option<Registration>,
    pub(super) daemon: Option<repos::DaemonRecord>,
    header: Vec<Value>,
}
fn daemon(tx: &Transaction<'_>, pin: &Pin) -> Result<Option<repos::DaemonRecord>> {
    Ok(repos::worktree(
        &Snapshot::borrowed(tx, StoreKind::Main),
        &pin.key().identity().worktree_id,
    )
    .map_err(store)?
    .and_then(|r| r.daemon))
}
fn header(status: &Status) -> Vec<Value> {
    [
        "revision",
        "fullSuite",
        "refinedRevision",
        "holds",
        "daemon",
    ]
    .map(|key| status.raw[key].clone())
    .into()
}
impl Guard {
    pub(super) fn capture(tx: &Transaction<'_>, i: &Inputs<'_>) -> Result<Self> {
        let pin = i.pin;
        let slots = [
            Slot::Turn,
            Slot::StopWait,
            Slot::Leaving,
            Slot::RegistrationOwed,
            Slot::Version,
        ]
        .into_iter()
        .map(|slot| Ok((slot, pin.read(tx, slot)?.stored().cloned())))
        .collect::<Result<_>>()?;
        let registration = registration(tx, pin.key())?;
        Ok(Self {
            pin: pin.clone(),
            tests: i.tests.guard().clone(),
            slots,
            bound: adjusted(tx, pin.key(), registration.clone())?,
            registration,
            daemon: daemon(tx, pin)?,
            header: header(i.status),
        })
    }
    /// Call in the main writer job. Keep the same external input for the
    /// header read; its hold probes were made outside SQL.
    pub fn revalidate(&self, tx: &Transaction<'_>, ext: &External) -> Result<bool> {
        if !self.pin.current(tx)? || !self.tests.revalidate(tx)? {
            return Ok(false);
        }
        for (slot, value) in &self.slots {
            if self.pin.read(tx, *slot)?.stored() != value.as_ref() {
                return Ok(false);
            }
        }
        Ok(daemon(tx, &self.pin)? == self.daemon
            && code_seen_up_to(tx, self.pin.key())? == self.bound
            && header(&ext.status(tx, &self.pin, None)?) == self.header)
    }
}
