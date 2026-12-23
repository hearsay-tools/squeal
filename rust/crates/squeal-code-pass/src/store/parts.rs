//! Source-sharing manifests. The stored prefix and delta pairs are part of the v1 contract.
use super::{
    Database, Store, StoreTx,
    coverage::{CoverageRecord, CoverageSource, inflate, stored},
};
use rusqlite::{OptionalExtension, Result, params};
use squeal_json::{Value, quote, to_string};
use squeal_keys::{digest::sha256_hex, js::sorted_unique};
use std::collections::{HashMap, hash_map::Entry};

pub(super) const REFRESH: i64 = 3_600_000;
const HEAD: &str = r#"{"v":1,"sources":[],"parts":"#;
pub(super) fn is_manifest(bytes: &[u8]) -> bool {
    bytes.starts_with(&stored(HEAD, false))
}

fn prefix(path: &str) -> String {
    format!("{{\"path\":{},", quote(path))
}
pub(crate) struct Manifest {
    pub parts: Vec<(String, i64)>,
    pub unread: Vec<String>,
}
fn manifest(bytes: &[u8]) -> Option<Manifest> {
    let v = inflate(bytes)?;
    let paths = v["unread"]
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<Vec<_>>>()?;
    let pairs = v["parts"].as_array()?;
    if !pairs.len().is_multiple_of(2) {
        return None;
    }
    let (mut at, mut id) = (0i64, 0i64);
    let mut parts = Vec::new();
    for pair in pairs.as_chunks::<2>().0 {
        at = at.checked_add(pair[0].as_i64()?)?;
        id = id.checked_add(pair[1].as_i64()?)?;
        if id < 1 {
            return None;
        }
        parts.push((paths.get(at as usize)?.to_string(), id));
    }
    let unread = v["unreadAt"]
        .as_array()?
        .iter()
        .map(|i| Some(paths.get(i.as_i64()? as usize)?.to_string()))
        .collect::<Option<_>>()?;
    Some(Manifest { parts, unread })
}
pub(super) fn ids(bytes: &[u8]) -> Vec<i64> {
    if !is_manifest(bytes) {
        return Vec::new();
    }
    manifest(bytes)
        .map(|m| m.parts.into_iter().map(|(_, id)| id).collect())
        .unwrap_or_default()
}
/// Parse manifests between snapshots. Part ids are never reused (AUTOINCREMENT);
/// a pruned or mismatched part becomes unread, never a negative hit.
pub(crate) struct Record {
    bytes: Vec<u8>,
    manifest: Option<Manifest>,
}
#[derive(Default)]
pub(crate) struct Parts(HashMap<i64, Option<Vec<u8>>>);
impl Parts {
    pub fn read(&mut self, db: &StoreTx, id: i64) -> Result<()> {
        if id > 0
            && let Entry::Vacant(slot) = self.0.entry(id)
        {
            let sql = "SELECT part FROM coverage_parts WHERE id=?";
            slot.insert(db.db.query_cached(sql, [id], |r| r.get(0)).optional()?);
        }
        Ok(())
    }
    fn part(&self, path: &str, id: i64) -> Option<&Vec<u8>> {
        let head = stored(&prefix(path), false);
        let part = self.0.get(&id)?.as_ref()?;
        (part.len() > head.len() && part.starts_with(&head)).then_some(part)
    }
    /// The source in one part. None if it is pruned, of another path or
    /// broken: then the record says nothing about this path.
    pub fn source(&self, path: &str, id: i64) -> Option<CoverageSource> {
        let mut bytes = stored(r#"{"v":1,"sources":["#, false);
        bytes.extend(self.part(path, id)?);
        bytes.extend(stored(r#"],"unread":[]}"#, true));
        let [source] = <[_; 1]>::try_from(CoverageRecord::decode(&bytes)?.sources).ok()?;
        Some(source)
    }
}
impl Record {
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        let manifest = if is_manifest(&bytes) {
            Some(manifest(&bytes)?)
        } else {
            None
        };
        Some(Self { bytes, manifest })
    }
    pub fn manifest(&self) -> Option<&Manifest> {
        self.manifest.as_ref()
    }
    pub fn read(&self, db: &StoreTx, parts: &mut Parts) -> Result<()> {
        for &(_, id) in self.manifest.iter().flat_map(|m| &m.parts) {
            parts.read(db, id)?;
        }
        Ok(())
    }
    pub fn assemble(self, rows: &Parts) -> Vec<u8> {
        let Some(Manifest { parts, mut unread }) = self.manifest else {
            return self.bytes;
        };
        let mut out = stored(r#"{"v":1,"sources":["#, false);
        let mut comma = false;
        for (path, id) in parts {
            if let Some(b) = rows.part(&path, id) {
                if comma {
                    out.extend(stored(",", false));
                }
                comma = true;
                out.extend(b);
            } else {
                unread.push(path);
            }
        }
        let left = to_string(&Value::from(sorted_unique(unread)));
        out.extend(stored(&format!("],\"unread\":{left}}}"), true));
        out
    }
}
impl Store {
    pub fn put_parts(
        &self,
        key: &str,
        version: i64,
        record: &CoverageRecord,
        at: i64,
    ) -> Result<()> {
        let parts = CoverageParts::new(record, version);
        self.write(|tx| StoreTx::new(tx).put_parts(key, &parts, at))
    }
}
/// Compute source hashes and encode payloads before entering a writer job.
pub struct CoverageParts {
    version: i64,
    tail: String,
    sources: Vec<(i64, String, Vec<u8>)>,
}
impl CoverageParts {
    pub fn new(record: &CoverageRecord, version: i64) -> Self {
        let paths = sorted_unique(
            record
                .sources
                .iter()
                .map(|s| s.path.clone())
                .chain(record.unread.iter().cloned()),
        );
        let index: HashMap<_, _> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| (p, i as i64))
            .collect();
        let mut unread: Vec<_> = record.unread.iter().map(|p| index[p]).collect();
        unread.sort_unstable();
        unread.dedup();
        let parts: Vec<_> = record
            .sources
            .iter()
            .map(|s| {
                let text = to_string(&s.json());
                let hash = sha256_hex(&[format!("{version}\n").as_bytes(), text.as_bytes()]);
                let head = prefix(&s.path);
                let mut bytes = stored(&head, false);
                bytes.extend(stored(&text[head.len()..], false));
                (index[&s.path], hash, bytes)
            })
            .collect();
        Self {
            version,
            sources: parts,
            tail: format!(
                ",\"unreadAt\":{},\"unread\":{}}}",
                to_string(&unread.into()),
                to_string(&Value::from(&paths))
            ),
        }
    }
}
impl StoreTx<'_> {
    /// SQLite assigns the part ids. Only the delta pairs depend on these ids.
    pub fn put_parts(&self, key: &str, parts: &CoverageParts, at: i64) -> Result<()> {
        let version = parts.version;
        let time = self.stored_at(key, version)?.map_or(at, |n| at.max(n + 1));
        let mut last = (0, 0);
        let mut pairs = Vec::new();
        for (position, hash, bytes) in &parts.sources {
            let known: Option<(i64, i64)> = self
                .db
                .query_cached(
                    "SELECT id,used_at FROM coverage_parts WHERE hash=?",
                    [hash],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let id = if let Some((id, used)) = known {
                if used < time - REFRESH {
                    self.db.execute_cached(
                        "UPDATE coverage_parts SET used_at=? WHERE id=?",
                        [time, id],
                    )?;
                }
                id
            } else {
                self.db.execute_cached(
                    "INSERT INTO coverage_parts(hash,part,used_at) VALUES (?,?,?)",
                    params![hash, bytes, time],
                )?;
                self.db.last_insert_rowid()
            };
            pairs.extend([position - last.0, id - last.1]);
            last = (*position, id);
        }
        let mut bytes = stored(HEAD, false);
        let tail = to_string(&pairs.into()) + &parts.tail;
        bytes.extend(stored(&tail, true));
        self.put_coverage(key, version, &bytes, time)
    }
}
