//! Key snapshots may change independently of a numbered revision. Preserve a
//! parked consumer's original index by value while repacking shared snapshots.
use super::{
    Key, Pin,
    slots::{all, put, without},
};
use rusqlite::{Error, Result, Transaction};
use squeal_json::{JsString, Object, Value, object, parse, quote};
use squeal_store::repos::{registered_meta_key, test_file_id};
use std::collections::{BTreeMap, HashSet};

const KEYS: &str = "registered-keys:";

fn snapshot<'a>(row: &'a Object, idx: &Value) -> Option<&'a Value> {
    let i = usize::try_from(idx.as_i64()?).ok()?;
    row.get("snapshots")?
        .as_array()?
        .get(i)
        .filter(|v| v.as_object().is_some())
}
impl Pin {
    /// Keys by testFileId. No snapshot means no before-edit evidence.
    pub fn keys(&self, tx: &Transaction<'_>) -> Result<Value> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        let row = all(tx, &self.key.meta(KEYS))?;
        let keys = row
            .get("slots")
            .and_then(|v| v.get(&self.key.slot()))
            .and_then(|i| snapshot(&row, i));
        Ok(keys.cloned().unwrap_or_else(|| object! {}))
    }
}

fn current(tx: &Transaction<'_>, key: &Key) -> Result<Value> {
    let mut q = tx.prepare(
        "SELECT project,path,key FROM test_file_keys
        WHERE worktree_id=? AND key IS NOT NULL ORDER BY project,path",
    )?;
    // Object::insert scans all prior properties. Assemble the ordered entries
    // once and use the JSON parser's indexed builder for project-sized maps.
    let mut keys = String::from("{");
    let mut rows = q.query([key.root()])?;
    while let Some(row) = rows.next()? {
        let id = test_file_id(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
        if keys.len() > 1 {
            keys.push(',');
        }
        keys.push_str(&quote(&id));
        keys.push(':');
        keys.push_str(&quote(row.get_ref(2)?.as_str()?));
    }
    keys.push('}');
    parse(&keys).map_err(|_| Error::InvalidQuery)
}

pub(super) fn record(
    tx: &Transaction<'_>,
    key: &Key,
    parked: &Object,
    resumed: bool,
) -> Result<()> {
    let live = all(tx, &registered_meta_key(key.root()))?;
    let target = key.slot();
    let fresh = if resumed {
        None
    } else {
        Some(current(tx, key)?)
    };
    pack(tx, key, fresh, |s| {
        (resumed || s != target) && (live.get(s).is_some() || parked.get(s).is_some())
    })
}

pub(super) fn forget(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    let target = key.slot();
    pack(tx, key, None, |s| s != target)
}

pub(super) fn forget_legacy(
    tx: &Transaction<'_>,
    key: &Key,
    legacy: &HashSet<String>,
) -> Result<()> {
    let name = key.meta(KEYS);
    let mut row = match all(tx, &name) {
        Ok(row) => row,
        Err(Error::InvalidQuery) => return Ok(()), // Preserve unreadable snapshot evidence.
        Err(e) => return Err(e),
    };
    let Some(previous) = row.get("slots").and_then(Value::as_object) else {
        return Ok(());
    };
    let kept = without(previous, legacy);
    if kept.len() == previous.len() {
        return Ok(());
    }
    // Repack only when every remaining reference can be preserved by value.
    if kept
        .iter()
        .any(|(k, i)| k.as_str().is_none() || snapshot(&row, i).is_none())
    {
        row.insert("slots", kept);
        return put(tx, &name, row.into());
    }
    put(tx, &name, packed(&row, None, |s| !legacy.contains(s)))
}

fn pack(
    tx: &Transaction<'_>,
    key: &Key,
    fresh: Option<Value>,
    keep: impl Fn(&str) -> bool,
) -> Result<()> {
    let name = key.meta(KEYS);
    let row = all(tx, &name)?;
    let next = packed(&row, fresh.map(|v| (key.slot(), v)), keep);
    put(tx, &name, next)
}

fn packed(row: &Object, fresh: Option<(String, Value)>, keep: impl Fn(&str) -> bool) -> Value {
    let mut snapshots = Vec::new();
    let mut slots = Object::new();
    let mut add = |s: &str, v: &Value| {
        let i = snapshots
            .iter()
            .position(|old| same(old, v))
            .unwrap_or_else(|| {
                snapshots.push(v.clone());
                snapshots.len() - 1
            });
        slots.insert(s, i as i64);
    };
    if let Some(previous) = row.get("slots").and_then(Value::as_object) {
        for (k, i) in previous.iter() {
            if let Some(s) = k.as_str()
                && keep(s)
                && let Some(v) = snapshot(row, i)
            {
                add(s, v);
            }
        }
    }
    if let Some((s, v)) = fresh {
        add(&s, &v);
    }
    object! {"snapshots"=>snapshots,"slots"=>slots}
}

fn same(a: &Value, b: &Value) -> bool {
    fn sorted(v: &Value) -> BTreeMap<&JsString, &Value> {
        v.as_object().unwrap().iter().collect()
    }
    a == b || sorted(a) == sorted(b)
}
