//! Per-worktree JSON objects. Compare only the consumer slot, not the shared row.
use super::{Key, Pin};
use rusqlite::{Error, OptionalExtension, Result, Transaction};
use squeal_json::{Object, Value, parse, to_string};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    RegistrationOwed,
    StopWait,
    Leaving,
    TestCommandDenied,
}
impl Slot {
    fn prefix(self) -> &'static str {
        match self {
            Self::RegistrationOwed => "registration-owed:",
            Self::StopWait => "stop-wait:",
            Self::Leaving => "leaving:",
            Self::TestCommandDenied => "test-command-denied:",
        }
    }
    pub(super) fn get(self, tx: &Transaction<'_>, key: &Key) -> Result<Option<Value>> {
        Ok(all(tx, &key.meta(self.prefix()))?.get(&key.slot()).cloned())
    }
    pub(super) fn write(self, tx: &Transaction<'_>, key: &Key, next: Option<Value>) -> Result<()> {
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
    let mut stmt = tx.prepare(
        "SELECT session_id||char(10)||agent_id FROM consumers WHERE worktree_id=?",
    )?;
    let live = stmt
        .query_map([key.root()], |r| r.get::<_, String>(0))?
        .collect::<Result<HashSet<_>>>()?;
    let mut merged = Object::new();
    for (k, v) in row.iter() {
        if k.as_str().is_some_and(|s| live.contains(s)) && (next.is_some() || k != &target.as_str())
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
}
impl Pin {
    pub fn read(&self, tx: &Transaction<'_>, slot: Slot) -> Result<Prior> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        Ok(Prior {
            pin: self.clone(),
            slot,
            value: slot.get(tx, &self.key)?,
        })
    }
}
impl Prior {
    pub fn stored(&self) -> Option<&Value> {
        self.value.as_ref()
    }
    pub fn primer(&self) -> Option<bool> {
        if self.slot != Slot::RegistrationOwed {
            return None;
        }
        self.stored()?["primer"].as_bool()
    }
    pub fn clear(self) -> Patch {
        Patch {
            prior: self,
            next: None,
        }
    }
}

#[derive(Clone)]
pub struct Patch {
    prior: Prior,
    next: Option<Value>,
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
        if old.pin != *pin || !seen.insert(old.slot) || old.slot.get(tx, &pin.key)? != old.value {
            return Ok(false);
        }
    }
    for p in patches {
        p.prior.slot.write(tx, &pin.key, p.next.clone())?;
    }
    Ok(true)
}
