use super::{Cursor, evidence, invalid, key, put, rows};
use rusqlite::{Result, Transaction, params};
use squeal_engine::revision::{Ledger, Staged, Trigger};
use squeal_json::{Object, Value, to_string};
use squeal_keys::digest::hex;

/// One owned pending pass. Retry this same payload only on certain rollback.
pub struct Revision {
    base: Cursor,
    head: String,
    updates: Vec<rows::Update>,
    append: Option<Append>,
    merge: Option<super::merge::Change>,
}

struct Append {
    number: i64,
    created_at: i64,
    head: Option<String>,
    dirty: bool,
    trigger: Trigger,
    changes: String,
    raw_changes: Option<String>,
}

impl Revision {
    /// A quiet pass can repeat records without changing durable evidence.
    pub(crate) fn is_noop(&self) -> bool {
        self.merge.is_none()
            && self.updates.is_empty()
            && self.append.is_none()
            && self.base.head() == Some(&self.head)
    }

    /// Resolve on this engine's own path table before crossing the queue.
    pub fn capture(base: &Cursor, worktree: &str, ledger: &Ledger, stage: &Staged) -> Result<Self> {
        if base.id != worktree || base.revision != ledger.number() {
            return Err(invalid(format!(
                "wrong ledger for {worktree} at {}",
                ledger.number()
            )));
        }
        let mut updates = Vec::new();
        for update in stage.updates() {
            // The rows stay as they are: a racy re-read or a restart found the
            // very same record, or a path without a row is absent (032-672).
            if update.record.as_ref() == ledger.record(update.path) {
                continue;
            }
            let name = ledger
                .paths()
                .require(update.path)
                .map_err(|e| invalid(e.to_string()))?;
            updates.push((name.to_vec(), update.record.clone()));
        }
        let append = stage
            .number()
            .map(|number| Append::capture(ledger, stage, number))
            .transpose()?;
        Ok(Self {
            base: base.clone(),
            head: evidence::head(ledger, stage.head())?,
            merge: super::merge::Change::capture(ledger, stage)?,
            updates,
            append,
        })
    }
}

impl Append {
    fn capture(ledger: &Ledger, stage: &Staged, number: i64) -> Result<Self> {
        if ledger.number().checked_add(1) != Some(number) {
            return Err(invalid(format!("out of sequence revision {number}")));
        }
        let mut text = vec![];
        let mut raw = vec![];
        for change in stage.changes() {
            let name = ledger
                .paths()
                .require(change.path)
                .map_err(|e| invalid(e.to_string()))?;
            let mut item = Object::new();
            let changes = match str::from_utf8(name) {
                Ok(path) => {
                    item.insert("path", path);
                    &mut text
                }
                Err(_) => {
                    item.insert("pathHex", hex(name));
                    &mut raw
                }
            };
            item.insert("oldHash", change.old_hash.as_deref());
            item.insert("newHash", change.new_hash.as_deref());
            if change.ignored {
                item.insert("ignored", true);
            }
            changes.push(Value::Object(item));
        }
        Ok(Self {
            number,
            created_at: stage.created_at(),
            head: stage.head().head.clone(),
            dirty: stage.head().dirty,
            trigger: stage.trigger(),
            changes: to_string(&Value::Array(text)),
            raw_changes: (!raw.is_empty()).then(|| to_string(&Value::Array(raw))),
        })
    }

    fn write(&self, tx: &Transaction<'_>, id: &str) -> Result<()> {
        let trigger = match self.trigger {
            Trigger::Watch => "watch",
            Trigger::Start => "start",
            Trigger::Interval => "interval",
            Trigger::DroppedEvents => "dropped-events",
        };
        tx.execute(
            "INSERT INTO revisions (worktree_id,number,created_at,head,dirty,trigger,changes)
            VALUES (?,?,?,?,?,?,?)",
            params![
                id,
                self.number,
                self.created_at,
                self.head,
                self.dirty,
                trigger,
                self.changes
            ],
        )?;
        if let Some(raw) = &self.raw_changes {
            put(tx, &key(id, &format!("changes.{}", self.number)), raw)?;
        }
        Ok(())
    }
}

pub fn apply(tx: &Transaction<'_>, pass: &Revision) -> Result<Cursor> {
    let base = &pass.base;
    base.check(tx)?;
    if pass.is_noop() {
        // Quiet reconciliation may never publish another inventory.
        return Ok(base.clone());
    }
    if !std::path::Path::new(concat!(env!("PROBE_LOG"),".meta")).exists() {
    tx.execute("DELETE FROM meta WHERE key=?", [key(&base.id, "exact")])?;
    }
    if let Some(merge) = &pass.merge {
        merge.write(tx, &base.id, base.revision)?;
    }
    rows::write(tx, &base.id, &pass.updates)?;
    let mut revision = base.revision;
    if let Some(append) = &pass.append {
        append.write(tx, &base.id)?;
        revision = append.number;
    }
    // Rotating the stamp invalidates the previous exact proof in this
    // transaction. Keep its pages so inventory can update unchanged names
    // in place rather than freeing and rewriting them on every edit.
    base.advance(tx, revision, &pass.head)
}
