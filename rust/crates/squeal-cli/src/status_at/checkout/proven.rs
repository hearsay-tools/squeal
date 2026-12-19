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
    let mut keys = read(folder);
    for (f, v) in &q.side.states {
        if known(v) && !q.facts.refused.contains_key(f) && c.blobs.contains_key(&f.path) {
            keys.insert(f.clone(), v["key"].clone());
        }
    }
    if !keys.is_empty() {
        let rows = keys
            .into_iter()
            .map(|(f, key)| {
                let mut row = f.json();
                set(&mut row, "key", key);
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
        .filter_map(|row| Some((File::from_json(row)?, row["key"].clone())))
        .collect()
}
