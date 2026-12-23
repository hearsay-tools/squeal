//! D5's counts of one import (`statusOf`, `ownOf`, `reasonOf`, `adoption` and `environmentOf` in
//! `src/core/status/imports.ts`), as its `ImportStatus` JSON.

use std::collections::HashMap;

use squeal_json::{JsString, Object, Value};
use squeal_store::StoreError;

use super::descriptor::{blocking_differences, node_gap};
use super::here::Here;
use super::js::{Part, concat, string_of};
use super::reads::MissingInput;
use super::tables::{ImportFile, ImportRecord, Listed, Refusal};

/// The reasons, in `ImportNotCurrent`'s order.
const REASONS: [&str; 8] = [
    "sameKeyKept",
    "sameKeyNotAdopted",
    "environment",
    "closure",
    "observed",
    "content",
    "keysPending",
    "noKey",
];
const CURRENT: &str = "current";

/// `sourceLabel`: `CI run <id> on <repository> at <commit8>`, or `local export at <commit8>`,
/// as a JavaScript string (the header's texts keep their lone surrogates).
pub fn source_label(header: &Value) -> JsString {
    let at = match header.get("commit").and_then(Value::as_js_str) {
        Some(commit) => commit.slice(0, 8),
        None => JsString::from("an unborn commit"),
    };
    let source = &header["source"];
    if source["kind"] == "local" {
        return concat([Part::Text("local export at "), Part::Js(&at)]);
    }
    // `??` takes over for `null` and a missing member alike.
    let or = |key: &str, fallback: &str| match source.get(key) {
        None | Some(Value::Null) => JsString::from(fallback),
        Some(value) => string_of(value),
    };
    let (run, repository) = (or("runId", "?"), or("repository", "an unnamed repository"));
    concat([
        Part::Text("CI run "),
        Part::Js(&run),
        Part::Text(" on "),
        Part::Js(&repository),
        Part::Text(" at "),
        Part::Js(&at),
    ])
}

/// `statusOf`: the import's counts over its rows of the listed files; `None` with no file here.
pub fn status_of(
    record: &ImportRecord,
    rows: &Listed,
    here: &Here<'_, '_>,
) -> Result<Option<Value>, StoreError> {
    let exported: HashMap<String, &ImportFile> =
        rows.exported.iter().map(|f| (f.id(), f)).collect();
    let mut further: HashMap<(String, String), &ImportFile> = HashMap::new();
    for f in &rows.further {
        further.entry((f.id(), f.key.clone())).or_insert(f);
    }
    let files: Vec<ImportFile> = rows
        .stored
        .iter()
        .filter(|f| here.keys.contains_key(&f.id()))
        .map(|f| own_of(f, &further, exported.get(&f.id()).copied(), here))
        .collect();
    if files.is_empty() {
        return Ok(None);
    }
    let mut counts = [0i64; 8];
    let (mut current_files, mut current_results) = (0i64, 0i64);
    let mut missing: Vec<MissingInput> = Vec::new();
    for file in &files {
        let reason = reason_of(file, here)?;
        match REASONS.iter().position(|r| *r == reason) {
            Some(i) => counts[i] += 1,
            None => current_files += 1,
        }
        if reason == "noKey" {
            for m in here.missing(file) {
                match missing.iter_mut().find(|known| known.key == m.key) {
                    Some(known) => *known = m.clone(),
                    None => missing.push(m.clone()),
                }
            }
        }
        current_results += here.imported_from(&file.id(), &record.id);
    }
    let mut status = Object::new();
    status.insert("importId", record.id.as_str());
    status.insert("source", source_label(&record.header));
    status.insert("commit", record.header["commit"].clone());
    status.insert("importedAt", record.imported_at.clone());
    status.insert("currentResults", current_results);
    status.insert("testFiles", i64::try_from(files.len()).unwrap_or(i64::MAX));
    status.insert("currentFiles", current_files);
    let not_current: Object = REASONS.iter().zip(counts).map(|(r, n)| (*r, n)).collect();
    status.insert("notCurrent", not_current);
    if !missing.is_empty() {
        missing.sort_by(|a, b| a.key.cmp(&b.key));
        let inputs: Vec<Value> = missing
            .into_iter()
            .map(|m| squeal_json::object! { "path" => m.path, "reason" => m.reason })
            .collect();
        status.insert("noKeyInputs", inputs);
    }
    if counts[2] == 0 {
        status.insert("environmentDifferences", Value::Array(Vec::new()));
    } else {
        environment_of(here, &files, &mut status)?;
    }
    Ok(Some(Value::Object(status)))
}

/// `ownOf`: the file as this worktree reads it: its own re-key, a further identity's row at its
/// key, the stored row, or the export's.
fn own_of(
    stored: &ImportFile,
    further: &HashMap<(String, String), &ImportFile>,
    exported: Option<&ImportFile>,
    here: &Here<'_, '_>,
) -> ImportFile {
    let own = here.rekey(stored);
    match own.and_then(|r| r.key.as_ref().map(|key| (r, key))) {
        Some((own, key)) => ImportFile {
            key: key.clone(),
            environment: own
                .environment
                .clone()
                .unwrap_or_else(|| stored.environment.clone()),
            closure: own
                .closure
                .clone()
                .unwrap_or_else(|| stored.closure.clone()),
            observed: own
                .observed
                .clone()
                .unwrap_or_else(|| stored.observed.clone()),
            ..stored.clone()
        },
        None => {
            let key = here.keys.get(&stored.id()).and_then(|k| k.key.clone());
            let Some(exported) = exported else {
                return stored.clone();
            };
            if key.as_deref() == Some(stored.key.as_str()) {
                return stored.clone();
            }
            match key.and_then(|key| further.get(&(stored.id(), key))) {
                Some(at) => ImportFile {
                    import_id: stored.import_id.clone(),
                    ..(*at).clone()
                },
                None => exported.clone(),
            }
        }
    }
}

/// `reasonOf`: why the file is not current from its import, or `current`.
fn reason_of(file: &ImportFile, here: &Here<'_, '_>) -> Result<&'static str, StoreError> {
    let key = here.keys.get(&file.id()).and_then(|k| k.key.as_deref());
    if key == Some(file.key.as_str()) {
        return adoption(file, here);
    }
    if key.is_none() {
        return Ok("noKey");
    }
    match here.rekey(file).and_then(|r| r.refused) {
        Some(Refusal::Environment) => return Ok("environment"),
        Some(Refusal::List | Refusal::Unproven) => return Ok("closure"),
        _ => {}
    }
    if let Some(ours) = here.environment_of(&file.project)
        && ours.hash != file.environment
        && !here.rekeys(&file.project, &file.environment)?
    {
        return Ok("environment");
    }
    if let Some(closure) = here.closure(file)?
        && !file.closure.is_empty()
        && closure != file.closure
    {
        return Ok("closure");
    }
    if here.observed(file)? != file.observed {
        return Ok("observed");
    }
    Ok(
        if here
            .waiting
            .contains(&JsString::from(file.import_id.as_str()))
        {
            "keysPending"
        } else {
            "content"
        },
    )
}

/// `adoption`: an equal key is current from the import only when every current state is its.
fn adoption(file: &ImportFile, here: &Here<'_, '_>) -> Result<&'static str, StoreError> {
    let id = file.id();
    let current = here.current(&id);
    if current > 0 {
        let imported = here.imported_from(&id, &file.import_id);
        return Ok(if imported == current {
            CURRENT
        } else {
            "sameKeyKept"
        });
    }
    Ok(if here.stored(&file.import_id, &file.key)? {
        "sameKeyNotAdopted"
    } else {
        "sameKeyKept"
    })
}

/// `environmentOf`: the named differences of each project whose environment differs, and D19's
/// Node, into `status`.
fn environment_of(
    here: &Here<'_, '_>,
    files: &[ImportFile],
    status: &mut Object,
) -> Result<(), StoreError> {
    let mut projects: Vec<&str> = Vec::new();
    let mut differing: Vec<(&str, &str)> = Vec::new();
    for f in files {
        if !projects.contains(&f.project.as_str()) {
            projects.push(&f.project);
        }
        let Some(ours) = here.environment_of(&f.project) else {
            continue;
        };
        if ours.hash == f.environment {
            continue;
        }
        match differing.iter_mut().find(|(p, _)| *p == f.project) {
            Some(entry) => entry.1 = &f.environment,
            None => differing.push((&f.project, &f.environment)),
        }
    }
    let mut named: Vec<Value> = Vec::new();
    let mut gaps = Vec::new();
    for (project, hash) in differing {
        let ours = here
            .environment_of(project)
            .and_then(|e| e.descriptor.as_ref());
        let theirs = here.environment(hash)?;
        let texts = blocking_differences(theirs.as_deref(), ours);
        if texts.is_empty() {
            continue;
        }
        gaps.push(node_gap(theirs.as_deref(), ours));
        let name = if project.is_empty() {
            "(default)"
        } else {
            project
        };
        named.extend(texts.into_iter().map(|d| {
            Value::from(if projects.len() == 1 {
                d
            } else {
                concat([Part::Text(name), Part::Text(": "), Part::Js(&d)])
            })
        }));
    }
    status.insert("environmentDifferences", named);
    if let Some((exported, ours)) = gaps.iter().find_map(|g| g.versions.clone()) {
        let only = gaps.iter().all(|g| g.only_node);
        status.insert(
            "node",
            squeal_json::object! { "exported" => exported, "here" => ours, "only" => only },
        );
    }
    Ok(())
}
