//! The registration and parked rows have different lifetimes from ordinary slots.
use super::{
    Facts, Key, Slot,
    slots::{self, all, put},
    snapshots,
};
use rusqlite::{Result, Transaction};
use squeal_json::{Object, Value, array, object};
use squeal_store::repos::registered_meta_key;

pub(super) const EXPIRY: i64 = 12 * 60 * 60 * 1000;
const PARKED: &str = "revision-registered-left:";
pub(super) const REGISTERED: &str = "revision-registered:";

pub(super) fn revision(tx: &Transaction<'_>, key: &Key) -> Result<i64> {
    tx.query_row(
        "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
        [key.root()],
        |r| r.get(0),
    )
}
impl Key {
    /// Also readable by Stop after the consumer expired. Bare revision or
    /// {since,gaps,scanned?,head?}, in the existing store encoding.
    pub fn registration(&self, tx: &Transaction<'_>) -> Result<Option<Value>> {
        Ok(all(tx, &registered_meta_key(self.root()))?
            .get(&self.slot())
            .cloned())
    }
}

fn registration(value: &Value) -> Option<Object> {
    let mut out = Object::new();
    if let Some(since) = value.as_i64() {
        out.insert("since", since);
        out.insert("gaps", array![]);
        return Some(out);
    }
    let gaps = value["gaps"].as_array()?;
    if !gaps.iter().all(|v| {
        matches!(
            v.as_array().map(Vec::as_slice),
            Some([Value::Int(_), Value::Int(_)])
        )
    }) {
        return None;
    }
    out.insert("since", value["since"].as_i64()?);
    out.insert("gaps", gaps);
    if let Some(n) = value["scanned"].as_i64() {
        out.insert("scanned", n);
    }
    if let Some(h) = value["head"].as_js_str() {
        out.insert("head", h);
    }
    Some(out)
}

fn retained(row: &Object, at: i64) -> Object {
    row.iter()
        .filter(|(_, v)| {
            v["leftTime"]
                .as_i64()
                .is_some_and(|t| t >= at.saturating_sub(EXPIRY))
        })
        .map(|(k, v)| (k, v.clone()))
        .collect()
}

pub(super) fn park(tx: &Transaction<'_>, key: &Key, at: i64) -> Result<()> {
    let current = key.registration(tx)?;
    slots::write(tx, key, REGISTERED, None)?;
    let Some(mut item) = current.as_ref().and_then(registration) else {
        return Ok(());
    };
    item.insert("leftAt", revision(tx, key)?);
    item.insert("leftTime", at);
    let edits = Slot::Edits.get(tx, key)?.unwrap_or(Value::Null);
    if edits["said"].as_bool() == Some(true) {
        item.insert("said", true);
    }
    if let Some(paths) = Slot::Uncovered.get(tx, key)?
        && paths.as_array().is_some_and(|a| !a.is_empty())
    {
        item.insert("uncovered", paths);
    }
    if let Some(n) = edits["since"].as_i64() {
        item.insert("editsSince", n);
    }
    if let Some(written) = edits.get("write") {
        item.insert("write", written.clone());
    }
    if let Some(reader) = Slot::Reader.get(tx, key)? {
        item.insert("reader", reader);
    }
    let name = key.meta(PARKED);
    let mut parked = retained(&all(tx, &name)?, at);
    parked.insert(key.slot(), item);
    put(tx, &name, parked.into())
}

/// The first HEAD survives a gap. Scan evidence only survives the same live
/// scan. Preserve even empty gaps because readers use the return revision.
pub(super) fn take_up(
    tx: &Transaction<'_>,
    key: &Key,
    revision: i64,
    facts: &Facts,
    at_start: bool,
) -> Result<()> {
    let name = key.meta(PARKED);
    let row = all(tx, &name)?;
    let slot = key.slot();
    let parked = retained(&row, facts.at);
    let back = parked
        .get(&slot)
        .filter(|v| registration(v).is_some() && v["leftAt"].as_i64().is_some());
    if row.get(&slot).is_some() {
        let others: Object = parked
            .iter()
            .filter(|(k, _)| k.as_str() != Some(slot.as_str()))
            .map(|(k, v)| (k, v.clone()))
            .collect();
        put(tx, &name, others.into())?;
    }
    let scanned = facts.scanned.filter(|_| at_start);
    let mut r = Object::new();
    if let Some(v) = back {
        let mut gaps = v["gaps"].as_array().unwrap().clone();
        let left = v["leftAt"].as_i64().unwrap();
        if revision >= left {
            gaps.push(array![left, revision]);
        }
        r.insert("since", v["since"].clone());
        r.insert("gaps", gaps);
        if let Some(h) = v["head"].as_js_str() {
            r.insert("head", h);
        }
        if let Some(n) = scanned
            && v["scanned"] == n
        {
            r.insert("scanned", n);
        }
        let paths = v["uncovered"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_js_str)
            .collect::<Vec<_>>();
        Slot::Uncovered.write(tx, key, (!paths.is_empty()).then(|| Value::from(paths)))?;
    } else {
        r.insert("since", revision);
        r.insert("gaps", array![]);
        if let Some(n) = scanned {
            r.insert("scanned", n);
        }
        if let Some(h) = &facts.head {
            r.insert("head", h);
        }
    }
    let encoded = if r.len() == 2
        && r.get("gaps")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    {
        r.get("since").unwrap().clone()
    } else {
        r.into()
    };
    slots::write(tx, key, REGISTERED, Some(encoded))?;
    snapshots::record(tx, key, &parked, back.is_some())?;
    let since = back
        .and_then(|v| v["editsSince"].as_i64())
        .unwrap_or(revision);
    let said = back.is_some_and(|v| v["said"].as_bool() == Some(true));
    // A subagent whose start this is has changed nothing. One that comes back
    // is what it was, and of one that is found at work nobody knows (032-900).
    let new = facts
        .engine
        .filter(|_| at_start && key.0.agent_id != "main");
    let reader = match back {
        Some(v) => v.get("reader").cloned(),
        None => new.map(|engine| object! {"engine"=>engine}),
    };
    Slot::Reader.write(tx, key, reader)?;
    let mut edits = object! {"since"=>since,"said"=>said};
    if let Some(written) = back.and_then(|v| v.get("write"))
        && let Value::Object(ref mut row) = edits
    {
        row.insert("write", written.clone());
    }
    Slot::Edits.write(tx, key, Some(edits))
}

pub(super) fn prune(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    let name = key.meta("rekeyed.");
    let entries = all(tx, &name)?;
    if entries.is_empty() {
        return Ok(());
    }
    let live = all(tx, &key.meta(Slot::Edits.prefix()))?;
    let parked = all(tx, &key.meta(PARKED))?;
    let since = live
        .iter()
        .filter_map(|(_, v)| v["since"].as_i64())
        .chain(parked.iter().filter_map(|(_, v)| v["editsSince"].as_i64()))
        .min()
        .unwrap_or(i64::MAX);
    let rest: Object = entries
        .iter()
        .filter(|(_, e)| !(e[0].is_null() && e[1].as_i64().is_some_and(|n| n <= since)))
        .map(|(k, v)| (k, v.clone()))
        .collect();
    if rest.is_empty() {
        tx.execute("DELETE FROM meta WHERE key=?", [name])?;
    } else if rest.len() != entries.len() {
        put(tx, &name, rest.into())?;
    }
    Ok(())
}
