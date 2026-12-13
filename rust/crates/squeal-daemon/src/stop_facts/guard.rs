use super::*;
use crate::consumers::{HandoffStamp, Key, Slot};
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

/// No consumer lifetime implied: a registration may survive expiry.
#[derive(Clone, PartialEq)]
pub struct EditProof {
    registration: Option<Registration>,
    daemon: Option<repos::DaemonRecord>,
}

/// Use before in-turn registration when no consumer exists. Pair with the
/// live revision from this same main snapshot, not the adjusted code bound.
pub fn edit_proof(tx: &Transaction<'_>, key: &Key) -> Result<EditProof> {
    let daemon = repos::worktree(
        &Snapshot::borrowed(tx, StoreKind::Main),
        &key.identity().worktree_id,
    )
    .map_err(store)?
    .and_then(|r| r.daemon);
    Ok(EditProof {
        registration: registration(tx, key)?,
        daemon,
    })
}

impl EditProof {
    pub fn edits<'a>(&'a self, clean_head: Option<&'a str>) -> stop::Edits<'a> {
        let registered = self.registration.as_ref();
        let scanned = registered.and_then(|r| r.scanned);
        stop::Edits {
            since: registered.map(|r| r.since as u64),
            same_scanned_daemon: self
                .daemon
                .as_ref()
                .is_some_and(|d| scanned == Some(d.started_at as f64)),
            registered_head: registered.and_then(|r| r.head.as_ref()?.as_str()),
            clean_head,
        }
    }
}

/// The durable part of an *immediate* effect, never a held report vote.
#[derive(Clone)]
pub struct Guard {
    pub(super) pin: Pin,
    tests: test_news::Guard,
    stamp: Option<crate::consumers::TurnStamp>,
    handoff: Option<HandoffStamp>,
    slots: Vec<(Slot, Option<Value>)>,
    pub(super) edits: EditProof,
    pub(super) bound: Option<Registration>,
    header: Vec<Value>,
}
fn header(status: &Status) -> Vec<Value> {
    [
        "revision",
        "fullSuite",
        "awaitingInstall",
        "refinedRevision",
        "holds",
        "daemon",
    ]
    .map(|key| status.raw[key].clone())
    .into()
}
impl Guard {
    pub(super) fn capture(tx: &Transaction<'_>, i: &Inputs<'_>, recorded: bool) -> Result<Self> {
        let pin = i.pin;
        let slots = [
            Slot::Turn,
            Slot::Liveness,
            Slot::StopWait,
            Slot::Leaving,
            Slot::RegistrationOwed,
            Slot::Version,
        ]
        .into_iter()
        .map(|slot| Ok((slot, pin.read(tx, slot)?.stored().cloned())))
        .collect::<Result<_>>()?;
        let edits = edit_proof(tx, pin.key())?;
        Ok(Self {
            pin: pin.clone(),
            tests: i.tests.guard().clone(),
            stamp: recorded.then(|| pin.turn_stamp(tx)).transpose()?,
            handoff: pin.handoff_stamp(tx)?,
            slots,
            bound: adjusted(tx, pin.key(), edits.registration.clone())?,
            edits,
            header: header(i.status),
        })
    }
    /// The nonce belongs to this observation, never to a later routing read.
    pub(crate) fn handoff(&self) -> Option<HandoffStamp> {
        self.handoff
    }

    /// Call in the main writer job. Keep the same external input for the
    /// header read; its hold probes were made outside SQL.
    pub fn revalidate(&self, tx: &Transaction<'_>, ext: &External) -> Result<bool> {
        if !self.pin.current(tx)? || !self.tests.revalidate(tx)? {
            return Ok(false);
        }
        if let Some(stamp) = &self.stamp
            && !stamp.current(tx)?
        {
            return Ok(false);
        }
        if let Some(handoff) = self.handoff()
            && !handoff.current(tx, &self.pin)?
        {
            return Ok(false);
        }
        for (slot, value) in &self.slots {
            if self.pin.read(tx, *slot)?.stored() != value.as_ref() {
                return Ok(false);
            }
        }
        let edits = edit_proof(tx, self.pin.key())?;
        Ok(edits == self.edits
            && adjusted(tx, self.pin.key(), edits.registration)? == self.bound
            && header(&ext.status(tx, &self.pin, None)?) == self.header)
    }
}
