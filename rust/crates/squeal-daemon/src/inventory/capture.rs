//! No path ids, Index, Scan, host or filesystem work cross the transaction boundary.
use super::{File, Inventory, Project, Walk};
use miniz_oxide::deflate::compress_to_vec;
use squeal_engine::{
    assembly::{WorktreeEngine, Write},
    keying::{Imports, ProjectKey},
    paths::PathId,
    revision::Ledger,
};
use squeal_json::{Value, array, to_string};
use squeal_keys::walk::walk_hash;
use std::{collections::HashMap, io};

fn path(ledger: &Ledger, id: PathId) -> io::Result<&str> {
    str::from_utf8(ledger.paths().require(id)?).map_err(io::Error::other)
}

fn names(ledger: &Ledger, ids: &[PathId]) -> io::Result<Value> {
    ids.iter()
        .map(|&id| path(ledger, id).map(Value::from))
        .collect::<io::Result<Vec<_>>>()
        .map(Value::Array)
}

impl Walk {
    // serializeImports: a JS Map, first insertion position and last value per path.
    pub(super) fn capture(ledger: &Ledger, imports: &[Imports]) -> io::Result<Self> {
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
        let bytes = compress_to_vec(json.as_bytes(), 6);
        Ok(Self {
            hash: walk_hash(json.as_bytes()),
            bytes,
        })
    }
}

impl Project {
    fn capture(ledger: &Ledger, project: &ProjectKey) -> io::Result<Self> {
        let descriptor = &project.environment.descriptor;
        Ok(Self {
            hash: project.environment.hash.clone(),
            descriptor: to_string(&descriptor.to_json()),
            files: to_string(&Value::from(project.walk_files(ledger)?)),
            roots: to_string(&names(
                ledger,
                project.roots.as_deref().unwrap_or_default(),
            )?),
            imports: Walk::capture(ledger, project.imports.as_deref().unwrap_or_default())?.bytes,
        })
    }
}

impl Inventory {
    /// Capture one pending full replacement, with the caller's epoch milliseconds.
    pub fn capture(engine: &WorktreeEngine, at: i64) -> io::Result<Self> {
        let Some((_, Write::Inventory(index))) = engine.pending() else {
            return Err(io::Error::other("no inventory pending"));
        };
        let ledger = engine.ledger();
        let mut projects = HashMap::new();
        for (name, project) in &index.projects {
            projects.insert(name.clone(), Project::capture(ledger, project)?);
        }
        let mut files = HashMap::new();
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
            // Keep membership, but never let that digest hit a previous result.
            let usable = if engine.tentative_inventory() {
                !engine.unresolved_dormant(&file)
            } else {
                key.unmade.is_empty()
            };
            let walk = match (&key.imports, usable) {
                (Some(imports), true) => Some(Walk::capture(ledger, imports)?),
                _ => None,
            };
            files.insert(
                file,
                File {
                    pending: None,
                    key: usable.then(|| key.key.clone()),
                    paths: to_string(&Value::from(key.closure_paths(ledger)?)),
                    walk,
                    has_view: key.view.is_some(),
                },
            );
        }
        // 032-394: inherited debt stays `queued` at its own key until claimed
        // or resolved, so no capture opens a NULL window; never at a new key.
        for (file, key) in engine.owed_rows() {
            if let Some(row) = files.get_mut(file)
                && row.key.as_deref() == Some(key)
            {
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
        Ok(Self {
            tentative: engine.tentative_inventory(),
            worktree: engine.worktree().into(),
            revision: ledger.number(),
            at,
            projects,
            files,
        })
    }
}
