//! The daemon can learn inputs and publish a new key at completion. Validate
//! the final inventory, not just the set the caller originally queued. After
//! retirement the durable key row alone cannot prove the bytes at that key.
use super::*;

// A runner can replace an input and restore its bytes before the final
// inventory. Pin the installed files' identity and change times as well as
// checking their actual Git blobs. Never reset this baseline between asks.
pub(super) fn stamp(c: &Call, id: &CommitIdentity) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    for path in sorted_unique(c.blobs.keys().filter(|p| !p.ends_with('/'))) {
        let m = Path::new(&id.tree).join(path).symlink_metadata()?;
        digest.update(m.dev().to_le_bytes());
        digest.update(m.ino().to_le_bytes());
        digest.update(m.ctime().to_le_bytes());
        digest.update(m.ctime_nsec().to_le_bytes());
    }
    Ok(squeal_keys::digest::hex(&digest.finalize()))
}
pub(super) fn unchanged(c: &Call, id: &CommitIdentity) -> Result<()> {
    let installed = fs::read_to_string(mailbox::inbox(id).join("installed"))?;
    if squeal_json::parse(&installed)?.as_str() != Some(&stamp(c, id)?) {
        return Err("tracked checkout inputs changed since installation".into());
    }
    Ok(())
}
fn path(dir: &Path) -> PathBuf {
    dir.with_extension("proven")
}

pub(in crate::status_at) fn verify(c: &Call, id: &CommitIdentity, q: &mut Queue) -> Result<()> {
    if q.changed.is_some() || q.revision.is_none() {
        return Ok(());
    }
    let root = Path::new(&id.tree);
    if let Some(p) = keyed::changed(c, root)? {
        q.changed = Some((p, "run"));
        return Ok(());
    }
    let mut selected = q.side.selected.clone();
    selected.extend(
        q.side
            .states
            .keys()
            .filter(|f| known(&q.side.states[*f]))
            .cloned(),
    );
    std::mem::swap(&mut q.side.selected, &mut selected);
    let facts = inputs::Facts::read(c, root, &mut q.side, deadline(10)).map_err(|e| e.message());
    q.side.selected = selected;
    q.facts.extend(&Value::Array(facts?.json()));
    unchanged(c, id)?;
    let _guard = lock(c)?;
    let folder = Path::new(&id.folder);
    if identity(c, folder)?.marker.daemon != id.marker.daemon || !alive(id) {
        return Err("checkout changed owner".into());
    }
    // A verified consumer key is useful to a former join. It is not a
    // certificate of the result: only the producer below can issue one.
    let mut keys = read(folder);
    let mut changed = false;
    for (f, v) in &q.side.states {
        if known(v)
            && v["origin"]["kind"] != "commit"
            && !q.facts.refused.contains_key(f)
            && c.blobs.contains_key(&f.path)
            && keys.get(f).is_none_or(|old| old["key"] != v["key"])
        {
            keys.insert(f.clone(), object! {"key"=>v["key"].clone()});
            changed = true;
        }
    }
    if changed {
        save(folder, keys)?;
    }
    Ok(())
}
fn save(folder: &Path, keys: HashMap<File, Value>) -> Result<()> {
    if !keys.is_empty() {
        let rows = keys
            .into_iter()
            .map(|(f, record)| {
                let mut row = f.json();
                set(&mut row, "record", record);
                row
            })
            .collect();
        write(&path(folder), &Value::Array(rows))?;
    }
    Ok(())
}

pub(super) fn read(dir: &Path) -> HashMap<File, Value> {
    let p = path(dir);
    if !p
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.uid() == host::uid() && m.mode() & 0o077 == 0)
    {
        return HashMap::new();
    }
    let v = fs::read_to_string(p)
        .ok()
        .and_then(|s| squeal_json::parse(&s).ok())
        .unwrap_or(Value::Null);
    list(&v)
        .iter()
        .filter_map(|row| Some((File::from_json(row)?, row["record"].clone())))
        .collect()
}

fn record(owner: &str, run: &str, key: &str, started: i64) -> Value {
    object! {"worktreeId"=>owner,"run"=>run,"key"=>key,"startedAt"=>started}
}

/// Lookup is by the producing registration, never by the requested ref or
/// today's environment. The registration survives removal of the checkout.
#[derive(Default)]
pub(in crate::status_at) struct Proofs {
    producers: HashMap<String, Option<Producer>>,
}
struct Producer {
    keys: HashMap<File, Value>,
    checking: Option<i64>,
}
impl Proofs {
    pub(in crate::status_at) fn accepts(
        &mut self,
        db: &squeal_store::Snapshot<'_>,
        c: &Call,
        file: &File,
        row: &squeal_states::results::ResultRow,
        state: &mut Value,
    ) -> std::result::Result<bool, squeal_store::StoreError> {
        use rusqlite::OptionalExtension;
        let owner = &row.worktree_id;
        if owner.starts_with("import:") {
            return Ok(true);
        }
        if !self.producers.contains_key(owner) {
            let Some(w) = squeal_store::repos::worktree(db, owner)? else {
                return Ok(false);
            };
            let root = Path::new(&w.root);
            let producer = if root.starts_with(Path::new(&w.common_dir).join("squeal/checkouts")) {
                if Path::new(&w.common_dir) != c.common
                    || layout::worktree_id_of_real_path(&w.root) != *owner
                {
                    return Ok(false);
                }
                let folder = root.parent().unwrap();
                // Read the watermark first: publication precedes its advance.
                let checking = commit_identity(&w.root).filter(alive).and_then(|id| {
                    fs::read_to_string(mailbox::inbox(&id).join("checked"))
                        .ok()?
                        .parse()
                        .ok()
                });
                Some(Producer {
                    keys: read(folder),
                    checking,
                })
            } else {
                None
            };
            self.producers.insert(owner.clone(), producer);
        }
        let Some(producer) = &self.producers[owner] else {
            return Ok(true);
        };
        let run = db
            .connection()
            .query_row(
                "SELECT rowid,started_at FROM runs
                 WHERE id=? AND worktree_id=? AND end_state='completed'",
                (&row.run_id, owner),
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|e| db.error(e))?;
        let Some((number, started)) = run else {
            return Ok(false);
        };
        if producer.keys.get(file) == Some(&record(owner, &row.run_id, &row.key, started)) {
            return Ok(true);
        }
        if producer.checking.is_some_and(|checked| number > checked) {
            set(state, "pending", "running");
        }
        Ok(false)
    }
}

// Native runs and their results are inserted together at completion. Take a
// cut before admission: reusing the path must not bless an older lease.
pub(super) fn begin(c: &Call, id: &CommitIdentity) -> Result<i64> {
    let last = squeal_store::read(&c.store, StoreKind::Main, |db| {
        db.connection()
            .query_row("SELECT coalesce(max(rowid),0) FROM runs", [], |r| {
                r.get::<_, i64>(0)
            })
            .map_err(|e| db.error(e))
    })?;
    write(&mailbox::inbox(id).join("checked"), &Value::from(last))?;
    Ok(last)
}

pub(super) fn complete(c: &Call, id: &CommitIdentity, checked: &mut i64) -> Result<()> {
    let owner = layout::worktree_id_of_real_path(&id.tree);
    let mut side = Side::default();
    let mut records = HashMap::new();
    let mut last = *checked;
    squeal_store::read(&c.store, StoreKind::Main, |db| {
        // A run can finish without a result at the projected key. Close
        // that cut too, so no waiter mistakes absent proof for work in flight.
        last = db
            .connection()
            .query_row(
                "SELECT coalesce(max(rowid),?1) FROM runs WHERE rowid>?1 AND worktree_id=?2",
                (*checked, &owner),
                |r| r.get(0),
            )
            .map_err(|e| db.error(e))?;
        if last == *checked {
            return Ok(());
        }
        let mut stmt = db.connection().prepare(
            "SELECT DISTINCT u.id,u.started_at,t.project,t.test_path,r.key
             FROM runs u CROSS JOIN results r ON r.run_id=u.id AND r.worktree_id=u.worktree_id
             JOIN checks t ON t.id=r.check_id
             JOIN test_file_keys k ON k.worktree_id=u.worktree_id AND k.project=t.project
                 AND k.path=t.test_path AND k.key=r.key
             WHERE u.rowid>?1 AND u.worktree_id=?2 AND u.started_at>=?3 AND u.end_state='completed'")
            .map_err(|e| db.error(e))?;
        let rows = stmt
            .query_map((*checked, &owner, id.marker.created_at), |r| {
                let file = File::new(r.get::<_, String>(2)?, r.get::<_, String>(3)?);
                let key = r.get::<_, String>(4)?;
                let proof = record(&owner, &r.get::<_, String>(0)?, &key, r.get(1)?);
                Ok((file, proof))
            })
            .map_err(|e| db.error(e))?;
        for row in rows {
            let (f, proof) = row.map_err(|e| db.error(e))?;
            side.selected.insert(f.clone());
            side.states
                .insert(f.clone(), object! {"key"=>proof["key"].clone()});
            records.insert(f, proof);
        }
        Ok(())
    })?;
    if last != *checked {
        if !records.is_empty() {
            seal(c, id, side, records)?;
        }
        write(&mailbox::inbox(id).join("checked"), &Value::from(last))?;
        *checked = last;
    }
    Ok(())
}

fn seal(
    c: &Call,
    id: &CommitIdentity,
    mut side: Side,
    records: HashMap<File, Value>,
) -> Result<()> {
    let root = Path::new(&id.tree);
    let facts = inputs::Facts::read(c, root, &mut side, deadline(10)).map_err(|e| e.message())?;
    let folder = Path::new(&id.folder);
    let clean = keyed::changed(c, root)?.is_none();
    let _guard = lock(c)?;
    // stop waits for this owner before removing the tree, even if the
    // registration has already gone away. Finish the last cut on that path.
    if identity(c, folder)?.marker.daemon != id.marker.daemon {
        return Err("checkout changed owner".into());
    }
    if clean && unchanged(c, id).is_ok() {
        let mut keys = read(folder);
        keys.extend(
            records
                .into_iter()
                .filter(|(f, _)| !facts.refused.contains_key(f) && c.blobs.contains_key(&f.path)),
        );
        save(folder, keys)?;
    }
    Ok(())
}
