//! Read durations without touching last_used_at. Read shared closures only
//! from this worktree or a peer with the same key before considering proxies.
use crate::{
    args::Spec,
    coverage::{self, View},
    declared::Rules,
    items,
    model::*,
    walks::{Environments, Graph},
};
use rusqlite::{OptionalExtension, params};
use squeal_json::Value;
use squeal_policy::{LoadedPolicy, facts::PolicyFacts};
use squeal_store::{
    Snapshot, StoreError,
    repos::{TestFileKey, test_file_keys},
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

fn duration(db: &Snapshot, row: &TestFileKey) -> rusqlite::Result<(Option<f64>, bool)> {
    let file = &row.test_file;
    let sum = |sql, args: &[&dyn rusqlite::ToSql]| -> rusqlite::Result<Option<f64>> {
        let mut stmt = db.connection().prepare(sql)?;
        let mut rows = stmt.query(args)?;
        let (mut max, mut tests, mut any) = (0f64, 0f64, false);
        while let Some(r) = rows.next()? {
            any = true;
            let ms = r.get::<_, f64>(1)?;
            if r.get::<_, String>(0)? == "file" {
                max = max.max(ms)
            } else {
                tests += ms;
            }
        }
        Ok(any.then_some(max.max(tests) / 1000.))
    };
    let current = sum(
        "SELECT c.kind,r.duration_ms FROM results r JOIN checks c ON c.id=r.check_id
         WHERE r.key=? ORDER BY c.project,c.test_path,c.kind,c.full_name",
        params![row.key],
    )?;
    if current.is_some() {
        return Ok((current, true));
    }
    let newest = sum(
        "SELECT c.kind,r.duration_ms FROM results r JOIN checks c ON c.id=r.check_id
         WHERE c.project=?1 AND c.test_path=?2 AND r.key=(
             SELECT r2.key FROM results r2 JOIN checks c2 ON c2.id=r2.check_id
             WHERE c2.project=?1 AND c2.test_path=?2
             ORDER BY r2.recorded_at DESC,r2.rowid DESC LIMIT 1)
         ORDER BY c.kind,c.full_name",
        params![file.project, file.path],
    )?;
    Ok((newest, false))
}

fn edits(db: &Snapshot, paths: &mut Paths) -> Result<Vec<Edit>, StoreError> {
    if !db.has_table("revisions")? {
        return Ok(vec![]);
    }
    let mut stmt = db
        .connection()
        .prepare(
            "SELECT created_at,changes FROM (
        SELECT created_at,changes,trigger,head,lag(head) OVER w previous,lag(number) OVER w prior
        FROM revisions WINDOW w AS (PARTITION BY worktree_id ORDER BY number))
        WHERE trigger='watch' AND prior IS NOT NULL AND head IS previous ORDER BY created_at",
        )
        .map_err(|e| db.error(e))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| db.error(e))?;
    rows.map(|row| {
        let (at, json) = row.map_err(|e| db.error(e))?;
        let changes = db.json("changes", &json)?;
        Ok(Edit {
            at,
            paths: items(&changes)
                .iter()
                .filter_map(|c| c["path"].as_js_str())
                .map(|p| paths.intern(p))
                .collect(),
        })
    })
    .collect()
}

fn closure(
    db: &Snapshot,
    id: &str,
    row: &TestFileKey,
    paths: &mut Paths,
) -> Result<Option<(Vec<Id>, bool, i64)>, StoreError> {
    let file = &row.test_file;
    let found = db
        .connection()
        .query_row(
            "SELECT f.closure_paths, f.updated_at, f.updated_by=?1 OR EXISTS(
             SELECT 1 FROM test_file_keys k WHERE k.worktree_id=f.updated_by
             AND k.project=f.project AND k.path=f.path AND k.key=?2)
         FROM test_files f WHERE f.project=?3 AND f.path=?4",
            params![id, row.key, file.project, file.path],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| db.error(e))?;
    found
        .map(|(json, at, trusted)| Ok((paths.list(&db.json("closure_paths", &json)?), trusted, at)))
        .transpose()
}

fn from_walk(graph: &Graph, paths: &Paths, path: Id, extras: impl Iterator<Item = Id>) -> Vec<Id> {
    let mut ids = vec![path];
    ids.extend(extras);
    for (&from, targets) in &graph.imports.edges {
        ids.push(from);
        ids.extend(targets);
    }
    ids.sort_by(|&a, &b| paths.cmp(a, b));
    ids.dedup();
    ids
}

fn observed(db: &Snapshot, project: &str, prefix: &str) -> Result<Value, StoreError> {
    let raw = db.meta(&format!("{prefix}.{project}"))?;
    Ok(raw
        .and_then(|s| squeal_json::parse(&s).ok())
        .unwrap_or(Value::Null))
}

pub fn snapshot(
    db: &Snapshot,
    code: &Path,
    id: &str,
    loaded: &LoadedPolicy,
    policy: &PolicyFacts,
    spec: &Spec,
) -> Result<(Model, coverage::Requests), StoreError> {
    let mut paths = Paths::default();
    let rows = test_file_keys(db, id)?;
    let suite: Vec<_> = rows.iter().map(|r| paths.id(&r.test_file.path)).collect();
    let mut present = vec![];
    for row in db.select(
        "file_hashes",
        &["path"],
        "WHERE worktree_id=? ORDER BY path",
        [id],
    )? {
        if let Some(p) = row.get("path").and_then(|v| v.as_text()) {
            present.push(paths.id(p));
        }
    }
    let inputs = loaded.policy.get("inputs").unwrap_or(&Value::Null);
    let mut hashed = None;
    let groups: Vec<_> = policy
        .groups()
        .iter()
        .filter(|g| g.select_kind() != "lint")
        .map(|g| {
            (
                g.name.to_string_lossy().into_owned(),
                g.at.to_string_lossy().into_owned(),
            )
        })
        .collect();
    let edges = db.has_table("test_file_imports")? && db.has_table("environment_walks")?;
    let mut stale = Stale::default();
    let mut envs = Environments::default();
    let mut tests = vec![];
    let mut maps = HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        let file = &row.test_file;
        let project = &file.project;
        let owner = policy.group_of(project, &file.path.encode_utf16().collect::<Vec<_>>());
        let group = groups
            .iter()
            .position(|(name, _)| owner.name == name.as_str())
            .expect("test group");
        let (name, at) = &groups[group];
        let fallback = at != "manual" || spec.promotes(name);
        let (duration, current) = duration(db, row).map_err(|e| db.error(e))?;
        if !maps.contains_key(project) {
            maps.insert(
                project,
                [
                    observed(db, project, "observed")?,
                    observed(db, project, "observedDirect")?,
                ],
            );
        }
        let mut observed = HashMap::new();
        for (map, bit) in maps[project].iter().zip([RUNTIME, CHILD]) {
            for p in paths.list(&map[file.path.as_str()]) {
                *observed.entry(p).or_default() |= bit;
            }
        }
        let walk = if edges {
            envs.read(db, &mut paths, row, fallback, &mut stale)?
        } else {
            None
        };
        let stored = closure(db, id, row, &mut paths)?;
        let path = suite[i];
        let closure = match (stored, &walk) {
            (Some((list, true, _)), _) => Some(list),
            (Some((list, false, time)), None | Some((_, Some(_)))) if fallback => {
                stale.closures.push(time);
                Some(list)
            }
            (_, Some((graph, time))) => {
                if let Some(at) = time {
                    stale.closures.push(*at);
                }
                let rules =
                    hashed.get_or_insert_with(|| Rules::build(inputs, &paths, &present, &suite));
                Some(from_walk(
                    graph,
                    &paths,
                    path,
                    rules.paths_for(i).chain(observed.keys().copied()),
                ))
            }
            _ => None,
        };
        tests.push(Test {
            project: project.clone(),
            path,
            runner: policy.runner_kind(project),
            group,
            at: at.clone(),
            duration,
            current,
            closure,
            observed,
            graph: walk.map(|(g, _)| g),
            coverage: View::default(),
            routes: HashMap::new(),
            sources: vec![],
            outside: 0,
        });
    }
    let mut seen: HashSet<_> = present.iter().copied().collect();
    for t in &tests {
        for &p in t.closure.iter().flatten() {
            if seen.insert(p) {
                present.push(p);
            }
        }
    }
    let rules = Rules::build(inputs, &paths, &present, &suite);
    let edits = edits(db, &mut paths)?;
    let mut model = Model {
        paths,
        tests,
        groups,
        rules,
        policy: loaded.typed(),
        runs_missing: policy.baseline_on_start() == "lookup-then-run-missing",
        edges,
        stale,
        by_path: HashMap::new(),
        own: HashMap::new(),
        edits,
    };
    let requests = coverage::Requests::new(db, code, &rows, &mut model)?;
    Ok((model, requests))
}
