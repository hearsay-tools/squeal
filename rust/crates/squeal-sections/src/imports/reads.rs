//! The store reads behind `Here` (`hereOf` in `src/core/status/imports.ts`): current states by
//! import (`importCountsByFile`), environments (`src/core/store/environments.ts`), the imports
//! the keys wait for (`importsWaiting`), the runtime files that keep a file from a key
//! (`missingInputs`), shared observed entries (`parseEntries`) and the list hashes
//! (`src/core/store/transfer-bundle.ts`).

use std::collections::{HashMap, HashSet};

use squeal_json::{JsString, Value};
use squeal_store::{Snapshot, StoreError};

use super::descriptor::{Descriptor, parse_descriptor};
use super::js::{Part, concat, string_of, text_of};
use crate::keys::test_file_id;

/// The prefix of a closure hash over the static list (`STATIC_LIST`).
pub const STATIC_LIST: &str = "static:";

/// Runtime-file reasons that keep a file from a key (`UNKEYING` in `import-missing.ts`).
const UNKEYING: [&str; 2] = ["missing", "not a regular file"];

/// One runtime file that keeps a file from a key (`ImportMissingInput`): its path as stored, the
/// path's text a `Map` keys it by (a JavaScript string), and its reason.
#[derive(Debug, Clone)]
pub struct MissingInput {
    pub key: JsString,
    pub path: Value,
    pub reason: String,
}

/// One project's environment this worktree keys with (`StoredEnvironment`).
pub struct StoredEnvironment {
    pub project: String,
    pub hash: String,
    pub descriptor: Option<Descriptor>,
}

/// `parseEntries(raw, "map")`: each entry's string paths; anything else is no entries. Entries
/// and paths are JavaScript strings, lone surrogates kept.
pub fn parse_entries(raw: Option<&str>) -> HashMap<JsString, Vec<JsString>> {
    let parsed = raw.and_then(|text| squeal_json::parse(text).ok());
    let Some(Value::Object(entries)) = parsed else {
        return HashMap::new();
    };
    entries
        .iter()
        .filter_map(|(entry, paths)| {
            let paths = paths.as_array()?;
            let strings = paths.iter().filter_map(|p| p.as_js_str().cloned());
            Some((entry.clone(), strings.collect()))
        })
        .collect()
}

/// `listHash`: the first 32 hex digits of sha256 over the sorted, distinct paths as JSON. The
/// paths sort by UTF-16 code units; `JSON.stringify` escapes a lone surrogate, so the hashed text
/// is well-formed.
pub fn list_hash<'a>(paths: impl IntoIterator<Item = &'a JsString>) -> String {
    let mut sorted: Vec<JsString> = paths.into_iter().cloned().collect();
    sorted.sort();
    sorted.dedup();
    let json = squeal_json::to_string(&Value::Array(sorted.into_iter().map(Value::from).collect()));
    let mut hash = squeal_keys::digest::sha256_text(&json);
    hash.truncate(32);
    hash
}

/// `staticListHash`: `listHash` of `paths` less the `observed` ones, marked `static:`.
pub fn static_list_hash(paths: &[JsString], observed: &[JsString]) -> String {
    let taken: HashSet<&JsString> = observed.iter().collect();
    let kept = paths.iter().filter(|p| !taken.contains(p));
    format!("{STATIC_LIST}{}", list_hash(kept))
}

pub type Counts = (HashMap<String, i64>, HashMap<String, HashMap<String, i64>>);

/// `importCountsByFile`, folded by `importOfIdentity` (`folded` in `imports.ts`).
pub fn import_counts(
    s: &Snapshot<'_>,
    worktree_id: &str,
    identities: &HashMap<String, String>,
) -> Result<Counts, StoreError> {
    let sql = "SELECT c.project, c.test_path, s.origin_kind, s.origin_worktree, COUNT(*) AS n
       FROM known_states s JOIN checks c ON c.id = s.check_id WHERE s.worktree_id = ?1
       AND s.validity = 'current' AND c.kind != 'setup'
       GROUP BY c.project, c.test_path, s.origin_kind, s.origin_worktree";
    let mut statement = s.connection().prepare(sql).map_err(|e| s.error(e))?;
    let rows = statement
        .query_map([worktree_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .map_err(|e| s.error(e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| s.error(e))?;
    let mut current: HashMap<String, i64> = HashMap::new();
    let mut imported: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (project, path, kind, worktree, n) in rows {
        let id = test_file_id(&project, &path);
        *current.entry(id.clone()).or_default() += n;
        // `originOf`: no kind and an import's mark as the worktree is that import's.
        if kind.is_some() {
            continue;
        }
        let Some(import_id) = worktree.as_deref().and_then(|w| w.strip_prefix("import:")) else {
            continue;
        };
        let of = super::here::import_of(identities, import_id);
        *imported.entry(id).or_default().entry(of).or_default() += n;
    }
    Ok((current, imported))
}

fn both_environment_tables(s: &Snapshot<'_>) -> Result<bool, StoreError> {
    Ok(s.has_table("environments")? && s.has_table("worktree_environment_hashes")?)
}

/// `worktreeEnvironments`: the environment of each project the worktree keys, by project.
pub fn worktree_environments(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Vec<StoredEnvironment>, StoreError> {
    if !both_environment_tables(s)? {
        return Ok(Vec::new());
    }
    let sql = "SELECT w.project, w.hash, e.descriptor
       FROM worktree_environment_hashes w LEFT JOIN environments e ON e.hash = w.hash
       WHERE w.worktree_id = ?1 ORDER BY w.project";
    let mut statement = s.connection().prepare(sql).map_err(|e| s.error(e))?;
    let rows = statement
        .query_map([worktree_id], |row| {
            Ok((
                text_of(row.get_ref(0)?),
                text_of(row.get_ref(1)?),
                row.get::<_, Option<String>>(2).ok().flatten(),
            ))
        })
        .map_err(|e| s.error(e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| s.error(e))?;
    Ok(rows
        .into_iter()
        .map(|(project, hash, descriptor)| StoredEnvironment {
            project,
            hash,
            descriptor: descriptor.as_deref().and_then(parse_descriptor),
        })
        .collect())
}

/// `readEnvironment`: the descriptor stored under `hash`, `None` when absent or unreadable.
pub fn read_environment(s: &Snapshot<'_>, hash: &str) -> Result<Option<Descriptor>, StoreError> {
    if !both_environment_tables(s)? {
        return Ok(None);
    }
    let rows = s.select("environments", &["descriptor"], "WHERE hash = ?1", [hash])?;
    Ok(rows
        .first()
        .and_then(|row| row.get("descriptor")?.as_text().and_then(parse_descriptor)))
}

/// `importsWaiting`: the imports whose observed entries the worktree's keys have not taken yet.
pub fn imports_waiting(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<HashSet<JsString>, StoreError> {
    let raw = s.meta(&format!("imports-waiting:{worktree_id}"))?;
    let parsed = raw.and_then(|text| squeal_json::parse(&text).ok());
    let Some(Value::Array(ids)) = parsed else {
        return Ok(HashSet::new());
    };
    Ok(ids
        .iter()
        .filter_map(|id| id.as_js_str().cloned())
        .collect())
}

/// `missingInputs`: by `testFileId` (a JavaScript string: a stored reader's project or path may
/// hold a lone surrogate, which no listed file's id equals), the conflicts of the applied
/// runtime-file record that keep the file from a key, each `{ path, reason }` as stored.
pub fn missing_inputs(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<HashMap<JsString, Vec<MissingInput>>, StoreError> {
    let mut out = HashMap::new();
    let Some(raw) = s.meta(&format!("runtimeFiles.{worktree_id}"))? else {
        return Ok(out);
    };
    let Ok(parsed) = squeal_json::parse(&raw) else {
        return Ok(out);
    };
    let Some(readers) = parsed.get("readers").and_then(Value::as_array) else {
        return Ok(out);
    };
    for reader in readers {
        let (Some(test_file), Some(conflicts)) = (
            reader.get("testFile"),
            reader.get("conflicts").and_then(Value::as_array),
        ) else {
            continue;
        };
        let found: Vec<MissingInput> = conflicts
            .iter()
            .filter_map(|c| {
                let reason = c
                    .get("reason")
                    .and_then(Value::as_str)
                    .filter(|r| UNKEYING.contains(r))?;
                let path = c.get("path").cloned().unwrap_or(Value::Null);
                Some(MissingInput {
                    key: string_of(&path),
                    path,
                    reason: reason.to_owned(),
                })
            })
            .collect();
        if !found.is_empty() {
            let (project, path) = (
                string_of(&test_file["project"]),
                string_of(&test_file["path"]),
            );
            let id = concat([Part::Js(&project), Part::Text("\0"), Part::Js(&path)]);
            out.insert(id, found);
        }
    }
    Ok(out)
}
