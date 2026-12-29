//! Shared map entries are added only where missing, never merged into an
//! existing entry. A daemon's own lists supersede the shared stored lists.
use super::*;
use squeal_policy::InputMatcher;
use std::collections::hash_map::Entry;

type Paths = HashMap<String, Vec<String>>;
#[derive(Default)]
pub(super) struct Shared(HashMap<String, Paths>);
fn meta(db: &Connection, key: &str) -> Result<Option<Value>> {
    let raw: Option<String> = db
        .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()?;
    Ok(raw.and_then(|s| parse(&s).ok()))
}
fn read(db: &Connection, key: &str) -> Result<Paths> {
    let Some(value) = meta(db, key)? else {
        return Ok(Paths::new());
    };
    Ok(entries(&value)
        .filter(|(_, v)| v.as_array().is_some())
        .map(|(k, v)| (k.to_owned(), strings(v)))
        .collect())
}
fn save(db: &Connection, key: &str, value: Value) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
        [key, &to_string(&value)],
    )?;
    Ok(())
}
impl Shared {
    pub fn observed(&mut self, db: &Connection, file: &TestFileRef) -> Result<Value> {
        let mut observed = Object::new();
        for name in MAPS {
            let paths = match self.0.entry(format!("{name}.{}", file.project)) {
                Entry::Vacant(e) => {
                    let stored = read(db, e.key())?;
                    e.insert(stored)
                }
                Entry::Occupied(e) => e.into_mut(),
            };
            if let Some(list) = paths.get(&file.path) {
                observed.insert(name, list.clone());
            }
        }
        Ok(observed.into())
    }
}
pub(super) fn startup(db: &Connection, project: &str) -> Result<Option<Vec<String>>> {
    Ok(meta(db, &format!("observedStartup.{project}"))?
        .filter(|v| v.as_array().is_some())
        .map(|v| strings(&v)))
}
pub(super) fn add_missing(
    db: &Connection,
    bundle: &Value,
    o: ImportOptions<'_>,
    counts: &mut ImportCounts,
) -> Result<()> {
    let mut groups = HashMap::<&str, Vec<&Value>>::new();
    for group in items(&bundle["testFiles"]).chunks(FILES) {
        let tx = slice(db)?;
        for f in group {
            let c = &f["closure"];
            let project = text(&f["project"]);
            groups.entry(project).or_default().push(f);
            if c["method"] == METHOD {
                counts.closures += db.execute(
                    "INSERT OR IGNORE INTO test_files
                    (project,path,closure_paths,complete,method,updated_at,updated_by) VALUES(?,?,?,?,?,?,?)",
                    params![project, text(&f["path"]), to_string(&c["paths"]), c["complete"].as_bool(),
                        METHOD, o.now, format!("import:{}", o.import_id)],
                )?;
            }
        }
        finish(tx)?;
    }
    // These maps are clone-wide. No observed entry can also mean a run
    // observed nothing. An import must not move that run's key (032-1120),
    // even when it was a failure, or made in a different worktree.
    let mut current = db.prepare(
        "SELECT DISTINCT c.project,c.test_path FROM known_states s
         JOIN checks c ON c.id=s.check_id WHERE s.validity='current'",
    )?;
    let mut protected = HashMap::<String, HashSet<String>>::new();
    let mut rows = current.query([])?;
    while let Some(row) = rows.next()? {
        protected
            .entry(row.get(0)?)
            .or_default()
            .insert(row.get(1)?);
    }
    drop(rows);
    for (project, files) in groups {
        let tx = slice(db)?;
        for name in MAPS {
            let key = format!("{name}.{project}");
            let mut stored = read(db, &key)?;
            let before = stored.len();
            for f in files.iter().rev() {
                if protected
                    .get(project)
                    .is_some_and(|paths| paths.contains(text(&f["path"])))
                {
                    continue;
                }
                if let Some(paths) = f["observed"].get(name) {
                    stored
                        .entry(text(&f["path"]).into())
                        .or_insert_with(|| sorted_unique(strings(paths)));
                }
            }
            if stored.len() == before {
                continue;
            }
            if name == "observed" {
                counts.observed += stored.len() - before;
            }
            let mut obj = Object::new();
            for k in sorted_unique(stored.keys()) {
                obj.insert(&k, stored.remove(&k).unwrap());
            }
            save(db, &key, obj.into())?;
        }
        finish(tx)?;
    }
    let startup_lists = items(&bundle["observedStartup"]);
    if startup_lists.is_empty() {
        return Ok(());
    }
    let tx = slice(db)?;
    for s in startup_lists {
        let project = text(&s["project"]);
        if !protected.contains_key(project) && startup(db, project)?.is_none() {
            save(
                db,
                &format!("observedStartup.{project}"),
                sorted_unique(strings(&s["paths"])).into(),
            )?;
            counts.startup += 1;
        }
    }
    finish(tx)
}
pub(super) fn stored(db: &Connection, file: &TestFileRef) -> Result<Option<Value>> {
    let row = db
        .query_row(
            "SELECT closure_paths,complete,method FROM test_files WHERE project=? AND path=?",
            [&file.project, &file.path],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((raw, complete, method)) = row else {
        return Ok(None);
    };
    if method != METHOD {
        return Err(format!("unknown closure method {method} for {}", file.path).into());
    }
    let paths = parse(&raw)?;
    Ok(Some(
        object! {"paths"=>paths,"complete"=>complete,"method"=>method},
    ))
}

/// Resolve each rule once against the commit, not the dirty working tree.
#[derive(Default)]
pub(super) struct Declared(Vec<(Option<InputMatcher>, Vec<String>)>);
impl Declared {
    pub fn new(here: &Rekeying<'_>) -> Result<Self> {
        let mut rules = vec![];
        if let (Some(input), Some(blobs), None) = (here.inputs, here.blobs, here.closures) {
            let selected = |v: &Value| -> Result<Vec<String>> {
                let m = InputMatcher::new(items(v).iter().filter_map(Value::as_js_str))
                    .map_err(|e| e.to_string())?;
                Ok(blobs
                    .keys()
                    .filter(|p| !p.ends_with('/') && p.as_str() != GIT_ENTRY && m.matches(p))
                    .cloned()
                    .collect())
            };
            if let Some(obj) = input.as_object() {
                for (k, v) in obj.iter() {
                    rules.push((
                        Some(InputMatcher::new([k]).map_err(|e| e.to_string())?),
                        selected(v)?,
                    ));
                }
            } else {
                rules.push((None, selected(input)?));
            }
        }
        Ok(Self(rules))
    }
    pub fn closure(
        &self,
        db: &Connection,
        here: &Rekeying<'_>,
        file: &TestFileRef,
        observed: &Value,
    ) -> Result<Option<Vec<String>>> {
        let mut paths = if let Some(lists) = here.closures {
            let Some(paths) = lists.get(file) else {
                return Ok(None);
            };
            paths.clone()
        } else {
            let Some(c) = stored(db, file)? else {
                return Ok(None);
            };
            let mut paths = strings(&c["paths"]);
            paths.retain(|p| !artifact(p));
            for (applies, selected) in &self.0 {
                if applies.as_ref().is_none_or(|m| m.matches(&file.path)) {
                    paths.extend_from_slice(selected);
                }
            }
            paths
        };
        paths.push(file.path.clone());
        let mut normalized = Vec::new();
        for p in paths {
            normalized.push(
                normalize(&p)
                    .ok_or_else(|| format!("invalid closure path {p} for {}", file.path))?,
            );
        }
        normalized.extend(
            strings(&observed["observed"])
                .iter()
                .filter(|p| !artifact(p))
                .filter_map(|p| normalize(p)),
        );
        normalized.retain(|p| {
            p.ends_with('/') || !(p.starts_with("node_modules/") || p.contains("/node_modules/"))
        });
        Ok(Some(sorted_unique(normalized)))
    }
}
fn normalize(p: &str) -> Option<String> {
    if p.ends_with('/') {
        return Some(p.into());
    }
    let slash = p.replace('\\', "/");
    if slash.starts_with('/')
        || (slash
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            && slash.get(1..3) == Some(":/"))
    {
        return None;
    }
    let mut out = vec![];
    for s in slash.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            _ => out.push(s),
        }
    }
    (!out.is_empty()).then(|| out.join("/"))
}
fn artifact(p: &str) -> bool {
    let p = p.trim_end_matches('/');
    p.ends_with(".pyc")
        || p.ends_with(".pyo")
        || p.split('/').any(|s| {
            s.starts_with(".venv")
                || matches!(
                    s,
                    "__pycache__"
                        | ".pytest_cache"
                        | ".ruff_cache"
                        | ".mypy_cache"
                        | ".tox"
                        | ".nox"
                        | ".hypothesis"
                        | "__pypackages__"
                )
        })
}
