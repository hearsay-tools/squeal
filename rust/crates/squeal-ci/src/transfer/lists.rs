//! Shared map entries are added only where missing, never merged into an
//! existing entry. A daemon's own lists supersede the shared stored lists.
use super::*;
mod declared;
pub(super) use declared::Declared;
pub use declared::moved;
use std::collections::hash_map::Entry;

type Paths = HashMap<String, Vec<String>>;
#[derive(Default)]
pub(super) struct Shared(HashMap<String, Paths>);
fn raw(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()?)
}
fn meta(db: &Connection, key: &str) -> Result<Option<Value>> {
    Ok(raw(db, key)?.and_then(|s| parse(&s).ok()))
}
fn read(db: &Connection, key: &str) -> Result<Paths> {
    decode(raw(db, key)?.as_deref())
}
fn decode(raw: Option<&str>) -> Result<Paths> {
    let Some(value) = raw.map(parse).transpose()? else {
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
pub type Protected = HashMap<String, HashSet<String>>;
/// The files of the export with a current state in any worktree.
///
/// These maps are clone-wide. No observed entry can also mean a run observed
/// nothing. An import must not move that run's key (032-1120), even when it was
/// a failure, or made in a different worktree. Ask for these files only: a list
/// of every current state read 425 MB of a used store, once more under the
/// writer's lock (032-1261).
///
/// All its reads see one moment. While a current state moves from one worktree
/// to another, the list of worktrees and their states would each miss it.
///
/// They read the rows as they are, also of a worktree in which a new file has
/// made every key unproven (`squeal_store::withdrawn`): the state counts again if
/// the listing finds its key, and a list of this import would move that key.
pub fn current_files(db: &Connection, bundle: &Value) -> rusqlite::Result<Protected> {
    let mut protected = Protected::new();
    let files = items(&bundle["testFiles"]);
    if files.is_empty() {
        return Ok(protected);
    }
    let read = db
        .is_autocommit()
        .then(|| db.unchecked_transaction())
        .transpose()?;
    let holders = holders(db)?;
    let mut current = db.prepare(&format!("{CURRENT} AND c.test_path=?3)"))?;
    for f in files {
        let (project, path) = (text(&f["project"]), text(&f["path"]));
        if current.query_row([&holders, project, path], |r| r.get(0))? {
            let paths = protected.entry(project.to_owned()).or_default();
            paths.insert(path.to_owned());
        }
    }
    if let Some(read) = read {
        read.commit()?;
    }
    Ok(protected)
}
const CURRENT: &str = "SELECT EXISTS(SELECT 1 FROM checks c CROSS JOIN main.known_states s
    ON s.check_id=c.id AND s.worktree_id IN (SELECT value FROM json_each(?1))
    WHERE s.validity='current' AND c.project=?2";

/// Every worktree with a state, also one that is not registered. One seek for
/// each: the states are ordered by worktree.
fn holders(db: &Connection) -> rusqlite::Result<String> {
    db.query_row(
        "WITH RECURSIVE w(id) AS (SELECT min(worktree_id) FROM main.known_states UNION ALL
           SELECT (SELECT min(worktree_id) FROM main.known_states WHERE worktree_id>w.id)
           FROM w WHERE id IS NOT NULL)
         SELECT json_group_array(id) FROM w WHERE id IS NOT NULL",
        [],
        |r| r.get(0),
    )
}
pub(super) fn closures(
    db: &Connection,
    files: &[Value],
    o: ImportOptions<'_>,
    counts: &mut ImportCounts,
) -> Result<()> {
    for f in files {
        let c = &f["closure"];
        let project = text(&f["project"]);
        if c["method"] == METHOD {
            counts.closures += db.execute(
                    "INSERT OR IGNORE INTO test_files
                    (project,path,closure_paths,complete,method,updated_at,updated_by) VALUES(?,?,?,?,?,?,?)",
                    params![project, text(&f["path"]), to_string(&c["paths"]), c["complete"].as_bool(),
                        METHOD, o.now, format!("import:{}", o.import_id)],
                )?;
        }
    }
    Ok(())
}

/// The stored image is compared again in the writer, so a concurrent run's
/// observations can never be overwritten by a map built before its commit.
pub struct Maps(Vec<(String, Option<String>, String)>);
impl Maps {
    pub(super) fn fresh(
        &self,
        db: &Connection,
        before: &Protected,
        bundle: &Value,
    ) -> Result<bool> {
        if !self.0.is_empty() && *before != current_files(db, bundle)? {
            return Ok(false);
        }
        for (key, old, _) in &self.0 {
            if &raw(db, key)? != old {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub(super) fn apply(&self, db: &Connection) -> Result<()> {
        for (key, _, new) in &self.0 {
            db.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
                [key, new],
            )?;
        }
        Ok(())
    }
}
fn groups(bundle: &Value) -> HashMap<&str, Vec<&Value>> {
    let mut groups = HashMap::<&str, Vec<&Value>>::new();
    for f in items(&bundle["testFiles"]) {
        groups.entry(text(&f["project"])).or_default().push(f);
    }
    groups
}
fn changes<'a>(
    db: &Connection,
    projects: impl Iterator<Item = (&'a str, Vec<&'a Value>)>,
    protected: &Protected,
    counts: &mut ImportCounts,
) -> Result<Maps> {
    let mut maps = Vec::new();
    for (project, files) in projects {
        for name in MAPS {
            let key = format!("{name}.{project}");
            let old = raw(db, &key)?;
            let mut stored = decode(old.as_deref())?;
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
            maps.push((key, old, to_string(&obj.into())));
        }
    }
    Ok(Maps(maps))
}
pub(super) fn prepare(db: &Connection, bundle: &Value, protected: &Protected) -> Result<Maps> {
    changes(
        db,
        groups(bundle).into_iter(),
        protected,
        &mut ImportCounts::default(),
    )
}
pub(super) fn add_missing(
    db: &Connection,
    bundle: &Value,
    o: ImportOptions<'_>,
    counts: &mut ImportCounts,
    protected: &Protected,
) -> Result<()> {
    for files in items(&bundle["testFiles"]).chunks(FILES) {
        let tx = slice(db)?;
        closures(db, files, o, counts)?;
        finish(tx)?;
    }
    for group in groups(bundle) {
        let tx = slice(db)?;
        changes(db, std::iter::once(group), protected, counts)?.apply(db)?;
        finish(tx)?;
    }
    add_startup(db, bundle, counts)
}
pub(super) fn add_startup(
    db: &Connection,
    bundle: &Value,
    counts: &mut ImportCounts,
) -> Result<()> {
    let startup_lists = items(&bundle["observedStartup"]);
    if startup_lists.is_empty() {
        return Ok(());
    }
    let tx = slice(db)?;
    let holders = holders(db)?;
    let mut current = db.prepare(&format!("{CURRENT})"))?;
    for s in startup_lists {
        let project = text(&s["project"]);
        if startup(db, project)?.is_none()
            && !current.query_row([&holders, project], |r| r.get::<_, bool>(0))?
        {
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
