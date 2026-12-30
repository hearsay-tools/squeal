//! No path ids, Index, Scan, host or filesystem work cross the transaction boundary.
use super::{File, Inventory, Project, made::Made};
use miniz_oxide::deflate::compress_to_vec;
use squeal_engine::{
    assembly::{Saving, WorktreeEngine, Write},
    keying::{Imports, Packed, ProjectKey},
    paths::PathId,
    revision::Ledger,
};
use squeal_json::{Value, array, object, to_string};
use squeal_keys::walk::walk_hash;
use std::{collections::HashMap, io, sync::Arc};

fn path(ledger: &Ledger, id: PathId) -> io::Result<&str> {
    str::from_utf8(ledger.paths().require(id)?).map_err(io::Error::other)
}

fn names(ledger: &Ledger, ids: &[PathId]) -> io::Result<Value> {
    ids.iter()
        .map(|&id| path(ledger, id).map(Value::from))
        .collect::<io::Result<Vec<_>>>()
        .map(Value::Array)
}

// serializeImports: a JS Map, first insertion position and last value per path.
pub(super) fn pack(ledger: &Ledger, imports: &[Arc<Imports>]) -> io::Result<Packed> {
    let mut positions = HashMap::new();
    let mut rows = Vec::with_capacity(imports.len());
    for entry in imports {
        let at = *positions.entry(entry.path).or_insert(rows.len());
        let row = array![
            path(ledger, entry.path)?,
            names(ledger, &entry.static_paths)?,
            names(ledger, &entry.dynamic)?
        ];
        if at == rows.len() {
            rows.push(row);
        } else {
            rows[at] = row;
        }
    }
    let json = to_string(&Value::Array(rows));
    let bytes = compress_to_vec(json.as_bytes(), 3);
    Ok(Packed {
        hash: walk_hash(json.as_bytes()),
        bytes: bytes.into(),
    })
}

impl Project {
    fn capture(ledger: &Ledger, project: &ProjectKey, made: &mut Made) -> io::Result<Self> {
        let descriptor = &project.environment.descriptor;
        Ok(Self {
            hash: project.environment.hash.clone(),
            descriptor: to_string(&descriptor.to_json()),
            files: to_string(&Value::from(project.walk_files(ledger)?)),
            roots: to_string(&names(
                ledger,
                project.roots.as_deref().unwrap_or_default(),
            )?),
            imports: made.graph(
                ledger,
                &descriptor.project,
                project.imports.as_deref().unwrap_or_default(),
            )?,
        })
    }
}

impl Inventory {
    /// Capture one pending full replacement, with the caller's epoch milliseconds.
    pub fn capture(engine: &WorktreeEngine, at: i64) -> io::Result<Self> {
        Self::capture_after(engine, at, &mut Made::default())
    }

    /// The same, with what earlier captures of this engine made.
    pub(crate) fn capture_after(
        engine: &WorktreeEngine,
        at: i64,
        made: &mut Made,
    ) -> io::Result<Self> {
        let Some((_, Write::Inventory(index))) = engine.pending() else {
            return Err(io::Error::other("no inventory pending"));
        };
        let ledger = engine.ledger();
        let mut projects = HashMap::new();
        for (name, project) in &index.projects {
            projects.insert(name.clone(), Project::capture(ledger, project, made)?);
        }
        let mut files = HashMap::new();
        let mut readers = vec![];
        for file in engine.inventory_files() {
            if let Some(key) = index.get(ledger, &file) {
                made.learn(ledger, &file, key.closure()?)?;
            }
        }
        for file in engine.inventory_files() {
            let key = index
                .get(ledger, &file)
                .ok_or_else(|| io::Error::other(format!("missing key for {file:?}")))?;
            if !projects.contains_key(&file.project) {
                return Err(io::Error::other(format!(
                    "missing environment for {file:?}"
                )));
            }
            // An unmade createdByRun input can have the same digest as the present file.
            // Keep membership, but never let that digest hit a previous result,
            // except one of a machine where the run has made it.
            let saving = engine.saving(&file, key);
            let usable = engine.keyed(&file, key);
            if !key.excluded.is_empty() || index.conflicts.contains_key(&file) {
                let conflicts = index
                    .conflicts
                    .get(&file)
                    .into_iter()
                    .flatten()
                    .map(|(p, why)| object! {"path"=>p.as_str(),"reason"=>*why})
                    .collect::<Vec<_>>();
                let verified =
                    !engine.tentative_inventory() && !matches!(saving, Saving::NotYet(_));
                let mut row = object! {
                    "testFile"=>file.json(),"key"=>usable.then_some(key.key.as_str()),
                    "paths"=>names(ledger, &key.excluded)?,"verified"=>verified,"conflicts"=>conflicts
                };
                if let Value::Object(o) = &mut row {
                    if !key.created.is_empty() {
                        o.insert("createdByRun", names(ledger, &key.created)?);
                    }
                    let missing = key
                        .excluded
                        .iter()
                        .copied()
                        .filter(|id| {
                            ledger.hash(*id) == squeal_engine::revision::Content::Absent
                                && !key.created.contains(id)
                        })
                        .collect::<Vec<_>>();
                    if !missing.is_empty() {
                        o.insert("missing", names(ledger, &missing)?);
                    }
                }
                readers.push(row);
            }
            let never = match saving {
                Saving::Never(_) => saving.refusal(),
                Saving::Yes | Saving::Elsewhere | Saving::NotYet(_) => None,
            };
            let walk = match (&key.imports, usable) {
                (Some(imports), true) => Some(key.pack.get(|| made.pack(ledger, imports))?),
                _ => None,
            };
            let paths = made.paths(&file);
            files.insert(
                file,
                File {
                    pending: None,
                    key: usable.then(|| key.key.clone()),
                    never,
                    paths,
                    walk,
                    has_view: key.view.is_some(),
                },
            );
        }
        made.keep(&files);
        // 032-394: owed work stays `queued` at the key written here, so no
        // capture opens a NULL window before its claim; never a new key.
        for (file, row) in &mut files {
            if engine.owes(file, row.key.as_deref()) {
                row.pending = Some("queued");
            }
        }
        // A relist may overlap an active flight. Never transfer its claim
        // to the replacement key or to a file withdrawn from that flight.
        for (file, key) in engine.live_claims() {
            if let Some(row) = files.get_mut(file)
                && row.key.as_deref() == Some(key)
            {
                row.pending = Some("running");
            }
        }
        let policy = engine.status_view().policy();
        let runtime = policy
            .policy
            .get("runtimeFiles")
            .and_then(Value::as_array)
            .filter(|rules| !rules.is_empty())
            .map(|_| {
                to_string(
                    &object! {"signature"=>squeal_status::runtime_signature(&policy),
                    "readers"=>readers,"notes"=>index.runtime_notes.clone()},
                )
            });
        Ok(Self {
            runtime,
            tentative: engine.tentative_inventory(),
            partial: engine.partial_inventory(),
            worktree: engine.worktree().into(),
            revision: ledger.number(),
            at,
            projects,
            files,
            failed: super::withheld::Failed::pending(engine),
        })
    }
}
