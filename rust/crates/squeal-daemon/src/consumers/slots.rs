//! Per-worktree JSON objects. Compare only the consumer slot, not the shared row.
use super::{Key, LeaveStamp, Pin, handoff, leaving, stamp};
use rusqlite::{Error, OptionalExtension, Result, Transaction};
use squeal_hooks::Harness;
use squeal_json::{JsString, Object, Value, object, parse, to_string};
use std::collections::HashSet;

// The common slots share one lifetime. Registration, parked registrations,
// snapshots and birth marks have their own rules in evidence and view.
macro_rules! slots {
    ($($slot:ident => $prefix:literal),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Slot { $($slot),+ }
        impl Slot {
            pub(super) const ALL: &[Self] = &[$(Self::$slot),+];
            pub(super) fn prefix(self) -> &'static str { match self { $(Self::$slot => $prefix),+ } }
        }
    }
}
slots! {
    Liveness => "liveness-told:", Revision => "revision-told:",
    SlowTier => "slow-tier-told:", Groups => "group-tiers-told:",
    Commit => "commit-told:", CountsOwed => "counts-owed:", Holds => "hold-told:",
    Turn => "turn:", Process => "harness-process:", Version => "consumer-version:",
    Edits => "edits:", Late => "edits-late:", Uncovered => "uncovered-told:",
    RegistrationOwed => "registration-owed:", StopWait => "stop-wait:",
    Leaving => "leaving:", Reader => "reader:", TestCommandDenied => "test-command-denied:",
    EditProgress => "edit-progress:",
}
impl Slot {
    pub(super) fn get(self, tx: &Transaction<'_>, key: &Key) -> Result<Option<Value>> {
        Ok(all(tx, &key.meta(self.prefix()))?.get(&key.slot()).cloned())
    }
    pub(super) fn write(self, tx: &Transaction<'_>, key: &Key, next: Option<Value>) -> Result<()> {
        if self == Self::Leaving {
            // All marks go through leaving::mark. Also clear the private half
            // on direct replacement, sweep, expiry and explicit departure.
            if next.is_some() {
                return Err(Error::InvalidQuery);
            }
            leaving::forget(tx, key)?;
        }
        if self == Self::Turn {
            // Direct writes are registration and cleanup, never idle updates.
            handoff::forget(tx, key)?;
        }
        write(tx, key, self.prefix(), next)
    }
}

pub(super) fn all(tx: &Transaction<'_>, name: &str) -> Result<Object> {
    let raw: Option<String> = tx
        .query_row("SELECT value FROM meta WHERE key=?", [name], |r| r.get(0))
        .optional()?;
    match raw.as_deref().map(parse) {
        None => Ok(Object::new()),
        Some(Ok(Value::Object(o))) => Ok(o),
        // Never overwrite unknown sibling evidence on decode failure.
        _ => Err(Error::InvalidQuery),
    }
}
/// Unlike normal registration writes, keep every unrelated slot, even if parked.
pub(super) fn without(row: &Object, removed: &HashSet<String>) -> Object {
    row.iter()
        .filter(|(k, _)| !k.as_str().is_some_and(|s| removed.contains(s)))
        .map(|(k, v)| (k, v.clone()))
        .collect()
}

pub(super) fn put(tx: &Transaction<'_>, name: &str, value: Value) -> Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
        [name, &to_string(&value)],
    )?;
    Ok(())
}
pub(super) fn write(
    tx: &Transaction<'_>,
    key: &Key,
    prefix: &str,
    next: Option<Value>,
) -> Result<()> {
    let name = key.meta(prefix);
    let row = all(tx, &name)?;
    let target = key.slot();
    if next.is_none() && row.get(&target).is_none() {
        return Ok(());
    }
    let mut stmt =
        tx.prepare("SELECT session_id||char(10)||agent_id FROM consumers WHERE worktree_id=?")?;
    let live = stmt
        .query_map([key.root()], |r| r.get::<_, String>(0))?
        .collect::<Result<HashSet<_>>>()?;
    let mut merged = Object::new();
    for (k, v) in row.iter() {
        if k.as_str().is_some_and(|s| live.contains(s)) && (next.is_some() || k != target.as_str())
        {
            merged.insert(k.clone(), v.clone());
        }
    }
    if let Some(value) = next {
        merged.insert(target, value);
    }
    put(tx, &name, merged.into())
}

#[derive(Clone)]
pub struct Prior {
    pin: Pin,
    slot: Slot,
    value: Option<Value>,
    stamp: Option<stamp::Stamp>,
}
impl Slot {
    fn stamp(
        self,
        tx: &Transaction<'_>,
        pin: &Pin,
        value: Option<&Value>,
    ) -> Result<Option<stamp::Stamp>> {
        match self {
            Self::Leaving => leaving::read(tx, pin, value),
            Self::Turn => handoff::read(tx, pin, value),
            _ => Ok(None),
        }
    }
}
impl Pin {
    pub fn read(&self, tx: &Transaction<'_>, slot: Slot) -> Result<Prior> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        let value = slot.get(tx, &self.key)?;
        let stamp = slot.stamp(tx, self, value.as_ref())?;
        Ok(Prior {
            pin: self.clone(),
            slot,
            value,
            stamp,
        })
    }
}
impl Prior {
    pub fn leave_stamp(&self) -> Option<LeaveStamp> {
        self.stamp
            .filter(|_| self.slot == Slot::Leaving)
            .map(LeaveStamp)
    }
    pub fn stored(&self) -> Option<&Value> {
        self.value.as_ref()
    }
    pub fn primer(&self) -> Option<bool> {
        if self.slot != Slot::RegistrationOwed {
            return None;
        }
        self.stored()?["primer"].as_bool()
    }
    pub fn waits(&self, harness: Harness) -> bool {
        self.slot == Slot::StopWait
            && self.stored().is_some_and(|v| {
                v["registeredAt"] == self.pin.registered_at && v[harness.name()] == crate::VERSION
            })
    }
    /// Compare a decision input without writing it, e.g. a waiter's idle turn.
    pub fn guard(self) -> Patch {
        Patch {
            next: self.value.clone(),
            prior: self,
            end: false,
        }
    }
    pub fn clear(self) -> Patch {
        Patch {
            prior: self,
            end: false,
            next: None,
        }
    }
}

#[derive(Clone)]
pub struct Patch {
    prior: Prior,
    next: Option<Value>,
    end: bool,
}

impl Patch {
    /// Inspect both sides of a slot CAS without copying either value.
    pub(crate) fn retained(&self) -> (&Pin, Slot, Option<&Value>, Option<&Value>) {
        (
            &self.prior.pin,
            self.prior.slot,
            self.prior.stored(),
            self.next.as_ref(),
        )
    }

    pub(super) fn belongs_to(&self, pin: &Pin) -> bool {
        self.prior.pin == *pin
    }
}

/// Check the whole batch before writing. False is a stale vote, not a SQL fault.
pub fn apply(tx: &Transaction<'_>, patches: &[Patch]) -> Result<bool> {
    let Some(first) = patches.first() else {
        return Ok(true);
    };
    let pin = &first.prior.pin;
    if !pin.current(tx)? {
        return Ok(false);
    }
    let mut seen = HashSet::new();
    for p in patches {
        let old = &p.prior;
        if old.pin != *pin || !seen.insert(old.slot) {
            return Ok(false);
        }
        let value = old.slot.get(tx, &pin.key)?;
        // A deferred progress cache owns no news. Another cache write may
        // win between offer and vote without invalidating accepted results.
        if old.slot != Slot::EditProgress
            && (value != old.value || old.slot.stamp(tx, pin, value.as_ref())? != old.stamp)
        {
            return Ok(false);
        }
    }
    let mut edits_changed = false;
    for p in patches {
        if p.prior.slot == Slot::EditProgress && p.prior.slot.get(tx, &pin.key)? != p.prior.value {
            continue;
        }
        if let (Slot::Leaving, Some(Value::Int(at))) = (p.prior.slot, &p.next) {
            leaving::mark(tx, pin, *at)?;
        } else if p.prior.slot == Slot::Turn && (p.end || p.next != p.prior.value) {
            handoff::write(tx, pin, p.next.clone(), p.prior.stamp, p.end)?;
        } else if p.next != p.prior.value {
            p.prior.slot.write(tx, &pin.key, p.next.clone())?;
            edits_changed |= p.prior.slot == Slot::Edits
                && p.next.as_ref().map(|v| &v["since"])
                    != p.prior.value.as_ref().map(|v| &v["since"]);
        }
    }
    if edits_changed {
        super::evidence::prune(tx, &pin.key)?;
    }
    Ok(true)
}

/// Encoded presence and hold facts come from header policy, not from clients.
/// Tier strings already contain JSON, as in delivery/slow-told.ts.
pub enum Change {
    Liveness(Value),
    Revision(i64),
    SlowTier(JsString),
    Groups(JsString),
    Commit(JsString),
    Holds(Vec<Value>),
    Edits {
        since: i64,
        said: bool,
    },
    /// Witnessed own edits, stored only with an ordinary delivery settlement.
    OwnEdits {
        since: i64,
        said: bool,
        write: Option<Value>,
    },
    EditProgress(Value),
    MayWrite(i64),
    Late(i64),
    EndLate(i64),
    Uncovered(Vec<JsString>),
    Leaving(i64),
    StopWait(Harness),
    Deny(i64),
    Reader(Value),
    Turn(super::Turn),
}
impl Pin {
    /// Only settlement End denotes a new handoff even at identical bytes.
    pub(crate) fn end_turn(&self, tx: &Transaction<'_>, turn: super::Turn) -> Result<Patch> {
        let mut patch = self.patch(tx, Change::Turn(turn))?;
        patch.end = true;
        Ok(patch)
    }

    /// Call in the same snapshot used for the decision. For a clear use read(...).clear().
    pub fn patch(&self, tx: &Transaction<'_>, change: Change) -> Result<Patch> {
        let (slot, value) = match change {
            Change::Liveness(v) => (Slot::Liveness, v),
            Change::Revision(n) => (Slot::Revision, n.into()),
            Change::SlowTier(v) => (Slot::SlowTier, v.into()),
            Change::Groups(v) => (Slot::Groups, v.into()),
            Change::Commit(v) => (Slot::Commit, v.into()),
            Change::Holds(v) => (
                Slot::Holds,
                if v.is_empty() { Value::Null } else { v.into() },
            ),
            Change::MayWrite(before) => {
                let mut value = self
                    .read(tx, Slot::Edits)?
                    .stored()
                    .cloned()
                    .unwrap_or(Value::Null);
                let Value::Object(ref mut row) = value else {
                    return Err(Error::InvalidQuery);
                };
                if row.get("write").is_none() {
                    row.insert("write", squeal_json::array![before, Value::Null]);
                } else if let Some(first) = row.get("write").and_then(|v| v[0].as_i64()) {
                    row.insert("write", squeal_json::array![first, Value::Null]);
                }
                (Slot::Edits, value)
            }
            Change::Edits { since, said } => {
                let prior = self.read(tx, Slot::Edits)?;
                let mut value = object! {"since"=>since,"said"=>said};
                // The queued line and its late/caught-up closure are one edit
                // window. Completion consumes it; a later edit needs a tool.
                if let Some(old) = prior.stored()
                    && old["since"].as_i64() == Some(since)
                    && let Some(before) = old["write"][0].as_i64()
                    && let Value::Object(ref mut row) = value
                {
                    let through = super::evidence::revision(tx, &self.key)?;
                    row.insert("write", squeal_json::array![before, through]);
                }
                (Slot::Edits, value)
            }
            Change::OwnEdits { since, said, write } => {
                let mut value = object! {"since"=>since,"said"=>said};
                if let Some(write) = write
                    && let Value::Object(ref mut row) = value
                {
                    row.insert("write", write);
                }
                (Slot::Edits, value)
            }
            Change::EditProgress(v) => (Slot::EditProgress, v),
            Change::Late(n) => (Slot::Late, n.into()),
            Change::EndLate(n) => (Slot::Late, object! {"ended"=>n}),
            Change::Uncovered(v) => (Slot::Uncovered, v.into()),
            // Retain a mark request as the timestamp, never the stored object.
            // Even equal-ms writes must differ from guards at held admission.
            Change::Leaving(at) if (0..=squeal_json::MAX_SAFE_INTEGER).contains(&at) => {
                (Slot::Leaving, at.into())
            }
            Change::Leaving(_) => return Err(Error::InvalidQuery),
            Change::StopWait(h) => (
                Slot::StopWait,
                object! {"registeredAt"=>self.registered_at,h.name()=>crate::VERSION},
            ),
            Change::Deny(n) => (Slot::TestCommandDenied, n.into()),
            Change::Reader(v) => (Slot::Reader, v),
            Change::Turn(turn) => (Slot::Turn, turn.encode()),
        };
        let prior = self.read(tx, slot)?;
        if slot == Slot::TestCommandDenied && prior.stored().is_some() {
            return Err(Error::InvalidQuery);
        }
        Ok(Patch {
            prior,
            end: false,
            next: (!value.is_null()).then_some(value),
        })
    }
}
