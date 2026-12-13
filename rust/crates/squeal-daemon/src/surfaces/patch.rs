//! The two views both store failures only. Apply a diff to exactly one
//! consumer, never a copy of the producer's state at acceptance time.
use super::{Target, meta, set};
use crate::writer::{Job, Priority};
use rusqlite::{Connection, Error, Result, params};
use squeal_json::{array, parse, to_string};
use squeal_store::{StoreKind, repos::Consumer};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Code,
    Lint,
}

impl Side {
    pub fn store(self) -> StoreKind {
        match self {
            Self::Code => StoreKind::Code,
            Self::Lint => StoreKind::Lint,
        }
    }
    pub(super) fn marks(self) -> &'static [&'static str] {
        match self {
            Self::Lint => &["lint-told"],
            Self::Code => &["seeded", "tooBigTold", "sentSummary", "excludeTold"],
        }
    }
}

pub(super) fn key(c: &Consumer, prefix: &str) -> String {
    format!("{prefix}:{}:{}:{}", c.worktree_id, c.session_id, c.agent_id)
}

// The TS mark alone can repeat on same-ms replacement or after a recovery.
// This extra scratch-only stamp also detects collisions in the TS colon key.
fn stamp(t: &Target, serial: i64) -> String {
    let c = &t.consumer;
    to_string(&array![
        c.session_id.as_str(),
        c.agent_id.as_str(),
        t.generation.0.as_str(),
        serial
    ])
}

fn serial(db: &Connection, t: &Target, replacing: bool) -> Result<Option<i64>> {
    let c = &t.consumer;
    let Some(raw) = meta(db, &key(c, "dev-surface"))? else {
        return Ok(None);
    };
    decode_serial(&raw, c, (!replacing).then_some(t.generation.0.as_str()))
}

pub(super) fn replacement_serial(raw: &str, c: &Consumer) -> Result<i64> {
    decode_serial(raw, c, None)?
        .and_then(|n| n.checked_add(1))
        .ok_or(Error::InvalidQuery)
}

fn decode_serial(raw: &str, c: &Consumer, generation: Option<&str>) -> Result<Option<i64>> {
    let a = parse(raw).map_err(|_| Error::InvalidQuery)?;
    if a[0] != c.session_id.as_str() || a[1] != c.agent_id.as_str() {
        return Err(Error::InvalidQuery);
    }
    if generation.is_some_and(|g| a[2] != g) {
        return Ok(None);
    }
    Ok(Some(a[3].as_i64().ok_or(Error::InvalidQuery)?))
}

#[derive(Clone, PartialEq)]
pub(super) struct View {
    pub threshold: Option<f64>,
    pub fingerprint: Option<String>,
    pub told: String,
    pub at: i64,
}

#[derive(Clone, PartialEq, Default)]
pub(super) struct Record {
    pub views: BTreeMap<(i64, String), View>,
    pub marks: BTreeMap<&'static str, String>,
}

fn record(db: &Connection, side: Side, c: &Consumer) -> Result<Record> {
    let mut record = Record::default();
    for &prefix in side.marks() {
        if let Some(raw) = meta(db, &key(c, prefix))? {
            record.marks.insert(prefix, raw);
        }
    }
    let fields = match side {
        Side::Code => "measure,threshold,NULL",
        Side::Lint => "'',NULL,fingerprint",
    };
    let sql = format!(
        "SELECT check_id,{fields},told,told_at FROM views WHERE worktree_id=? AND session_id=? AND agent_id=? AND outcome='fail'"
    );
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query([&c.worktree_id, &c.session_id, &c.agent_id])?;
    while let Some(r) = rows.next()? {
        record.views.insert(
            (r.get(0)?, r.get(1)?),
            View {
                threshold: r.get(2)?,
                fingerprint: r.get(3)?,
                told: r.get(4)?,
                at: r.get(5)?,
            },
        );
    }
    Ok(record)
}

/// One held effect. Server/registration and timely vote checks belong to
/// the submitter. The side writer checks the generation and prior slot again.
pub struct Patch {
    target: Target,
    side: Side,
    serial: i64,
    pub(super) prior: Record,
    pub(super) next: Record,
}

impl Patch {
    /// Record count and owned text bytes retained by the two snapshots.
    pub(crate) fn retained(&self) -> (usize, usize) {
        let mut rows = 0;
        let mut bytes = 0usize;
        for record in [&self.prior, &self.next] {
            rows += record.views.len() + record.marks.len();
            for ((_, measure), view) in &record.views {
                bytes = bytes
                    .saturating_add(measure.capacity())
                    .saturating_add(view.fingerprint.as_ref().map_or(0, String::capacity))
                    .saturating_add(view.told.capacity());
            }
            for mark in record.marks.values() {
                bytes = bytes.saturating_add(mark.capacity());
            }
        }
        (rows, bytes)
    }

    pub fn target(&self) -> &Target {
        &self.target
    }
    pub fn side(&self) -> Side {
        self.side
    }
    pub fn prior_mark(&self) -> &str {
        let prefix = self.side.marks()[0];
        &self.prior.marks[prefix]
    }
    pub(super) fn read(db: &Connection, side: Side, target: &Target) -> Result<Self> {
        let serial = serial(db, target, false)?.ok_or(Error::QueryReturnedNoRows)?;
        let prior = record(db, side, &target.consumer)?;
        if !prior.marks.contains_key(side.marks()[0]) {
            return Err(Error::QueryReturnedNoRows);
        }
        Ok(Self {
            target: target.clone(),
            side,
            serial,
            next: prior.clone(),
            prior,
        })
    }
    pub(super) fn changed(self) -> Option<Self> {
        (self.next != self.prior).then_some(self)
    }
    /// A committed false means superseded. No retry on an ambiguous reply.
    pub fn acknowledge(self) -> Job<bool> {
        Job::new(
            self.target.consumer.worktree_id.clone(),
            Priority::Edit,
            move |db| {
                let c = &self.target.consumer;
                if serial(db, &self.target, false)? != Some(self.serial)
                    || record(db, self.side, c)? != self.prior
                {
                    return Ok(false);
                }
                for (id, m) in self
                    .prior
                    .views
                    .keys()
                    .filter(|k| !self.next.views.contains_key(*k))
                {
                    match self.side {
                        Side::Code => db.execute(
                            "DELETE FROM views WHERE worktree_id=? AND session_id=? AND agent_id=?
                             AND check_id=? AND measure=?",
                            params![c.worktree_id,c.session_id,c.agent_id,id,m],
                        )?,
                        Side::Lint => db.execute(
                            "DELETE FROM views WHERE worktree_id=? AND session_id=? AND agent_id=? AND check_id=?",
                            params![c.worktree_id,c.session_id,c.agent_id,id],
                        )?,
                    };
                }
                write(
                    db,
                    self.side,
                    &self.target,
                    &self.prior,
                    &self.next,
                    self.serial + 1,
                )?;
                Ok(true)
            },
        )
    }
}

fn write(
    db: &Connection,
    side: Side,
    t: &Target,
    prior: &Record,
    next: &Record,
    n: i64,
) -> Result<()> {
    let c = &t.consumer;
    for &prefix in side.marks() {
        if prior.marks.get(prefix) == next.marks.get(prefix) {
            continue;
        }
        if let Some(value) = next.marks.get(prefix) {
            set(db, &key(c, prefix), value)?;
        } else {
            db.execute("DELETE FROM meta WHERE key=?", [key(c, prefix)])?;
        }
    }
    for ((id, m), v) in next
        .views
        .iter()
        .filter(|(k, v)| prior.views.get(*k) != Some(*v))
    {
        match side {
            Side::Code => db.execute(
                "INSERT OR REPLACE INTO views(worktree_id,session_id,agent_id,check_id,
                    measure,outcome,threshold,told,told_at) VALUES (?,?,?,?,?,'fail',?,?,?)",
                params![
                    c.worktree_id,
                    c.session_id,
                    c.agent_id,
                    id,
                    m,
                    v.threshold,
                    v.told,
                    v.at
                ],
            )?,
            Side::Lint => db.execute(
                "INSERT OR REPLACE INTO views(worktree_id,session_id,agent_id,check_id,
                    outcome,fingerprint,told,told_at) VALUES (?,?,?,?,'fail',?,?,?)",
                params![
                    c.worktree_id,
                    c.session_id,
                    c.agent_id,
                    id,
                    v.fingerprint,
                    v.told,
                    v.at
                ],
            )?,
        };
    }
    set(db, &key(c, "dev-surface"), &stamp(t, n))
}

fn clear(db: &Connection, c: &Consumer) -> Result<()> {
    db.execute(
        "DELETE FROM views WHERE worktree_id=? AND session_id=? AND agent_id=?",
        [&c.worktree_id, &c.session_id, &c.agent_id],
    )?;
    Ok(())
}

pub(super) fn seed(db: &Connection, side: Side, t: &Target, next: &Record) -> Result<()> {
    let n = serial(db, t, true)?.unwrap_or(0);
    let next_serial = n.checked_add(1).ok_or(Error::InvalidQuery)?;
    clear(db, &t.consumer)?;
    write(db, side, t, &Record::default(), next, next_serial)
}

/// Submit for each departed consumer, including swept children. Keep code's
/// once-per-session hints and standing summary across resume.
pub fn cleanup(side: Side, t: Target) -> Job<bool> {
    Job::new(t.consumer.worktree_id.clone(), Priority::Edit, move |db| {
        if serial(db, &t, false)?.is_none() {
            return Ok(false);
        }
        clear(db, &t.consumer)?;
        for prefix in ["dev-surface", side.marks()[0]] {
            db.execute("DELETE FROM meta WHERE key=?", [key(&t.consumer, prefix)])?;
        }
        Ok(true)
    })
}
