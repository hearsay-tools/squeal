//! D2: export whole passing files only, in the order of the stored keys.
use super::*;
use rusqlite::Statement;
use std::collections::BTreeSet;

pub struct ExportedResults {
    pub bundle: Value,
    pub counts: Value,
    pub absolute: Vec<Value>,
}
fn absolute(p: &str) -> bool {
    p.starts_with(['/', '\\'])
        || (p.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && p.as_bytes().get(1) == Some(&b':'))
}
fn absolute_in(file: &Value, rows: &[Value]) -> Option<String> {
    std::iter::once(text(&file["path"]))
        .chain(items(&file["closure"]["paths"]).iter().map(text))
        .chain(entries(&file["observed"]).flat_map(|(_, v)| items(v).iter().map(text)))
        .chain(rows.iter().map(|r| text(&r["location"]["path"])))
        .find(|p| absolute(p))
        .map(str::to_owned)
}
fn rows(db: &Connection, worktree: &str) -> Result<HashMap<TestFileRef, Vec<Value>>> {
    let mut q = db.prepare(
        "SELECT k.project,k.path,k.key,c.kind,c.full_name,r.outcome,r.duration_ms,
        r.location_path,r.location_line,r.location_column FROM test_file_keys k
        JOIN checks c ON c.project=k.project AND c.test_path=k.path
        JOIN results r ON r.check_id=c.id AND r.key=k.key
        WHERE k.worktree_id=? AND k.key IS NOT NULL
        ORDER BY k.project,k.path,c.kind,c.full_name",
    )?;
    let mut rows = q.query([worktree])?;
    let mut by_file = HashMap::<_, Vec<_>>::new();
    while let Some(row) = rows.next()? {
        let file = TestFileRef::new(row.get::<_, String>(0)?, row.get::<_, String>(1)?);
        let kind: String = row.get(3)?;
        let outcome: String = row.get(5)?;
        if !matches!(kind.as_str(), "test" | "file" | "setup")
            || !matches!(outcome.as_str(), "pass" | "skip" | "fail")
        {
            return Err(format!("invalid result for {}: {kind} {outcome}", file.path).into());
        }
        let full_name = (kind == "test").then_some(row.get::<_, String>(4)?);
        let location = match row.get::<_, Option<String>>(7)? {
            None => Value::Null,
            Some(path) => {
                object! {"path"=>path,"line"=>row.get::<_,i64>(8)?,"column"=>row.get::<_,i64>(9)?}
            }
        };
        let result = object! {"project"=>&file.project,"testPath"=>&file.path,"kind"=>kind,"fullName"=>full_name,
        "location"=>location,"key"=>row.get::<_,String>(2)?,"outcome"=>outcome,"durationMs"=>row.get::<_,f64>(6)?};
        by_file.entry(file).or_default().push(result);
    }
    Ok(by_file)
}

/// Whether a result of this key can be of a test that asked more of `.git` than its
/// kind. A run of our own is only saved if the key has all that it asked, but for the
/// size and the times of a linked worktree's `.git` file. An import with `GIT_SAID`
/// stored no row that did not say it, and one by an older Squeal did.
fn unsure(db: &Connection, file: &Value, linked: bool) -> Result<bool> {
    let imports = db.table_exists(None, "imports")?;
    let said = format!(
        "EXISTS(SELECT 1 FROM imports i WHERE i.id=substr(r.run_id,8)
         AND json_extract(i.header,'$.{}'))",
        git_looks::GIT_SAID
    );
    let sql = format!(
        "SELECT 1 FROM checks c JOIN results r ON r.check_id=c.id AND r.key=?
         WHERE c.project=? AND c.test_path=?
         AND CASE WHEN r.run_id LIKE 'import:%' THEN NOT {} ELSE ? END",
        if imports { &said } else { "0" }
    );
    let [key, project, path] = ["key", "project", "path"].map(|name| text(&file[name]));
    Ok(db
        .prepare(&sql)?
        .exists(params![key, project, path, linked])?)
}

/// Whether the stored sets are whole: as their run recorded them, or as an
/// import gave them. Nothing is known of a run without a record, such as a
/// stable daemon's.
struct Recorded<'a> {
    rows: Statement<'a>,
    files: Statement<'a>,
    given: Option<Statement<'a>>,
    runs: HashMap<String, HashMap<TestFileRef, Vec<String>>>,
}

impl<'a> Recorded<'a> {
    fn new(db: &'a Connection) -> Result<Self> {
        let imports = db
            .prepare("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='imports'")?
            .exists([])?;
        let given = "SELECT i.header FROM imports i JOIN import_files f ON f.import_id=i.id
            WHERE 'import:'||i.id=? AND f.project=? AND f.path=? AND f.key=?";
        Ok(Self {
            given: imports.then(|| db.prepare(given)).transpose()?,
            rows: db.prepare(
                "SELECT c.kind,c.full_name,r.outcome,r.run_id FROM checks c
                JOIN results r ON r.check_id=c.id AND r.key=?
                WHERE c.project=? AND c.test_path=? AND c.kind IN ('test','file')
                ORDER BY r.rowid",
            )?,
            files: db.prepare("SELECT test_files FROM runs WHERE id=?")?,
            runs: HashMap::new(),
        })
    }

    fn sets(&mut self, run: &str) -> Result<&HashMap<TestFileRef, Vec<String>>> {
        if !self.runs.contains_key(run) {
            let text: Option<String> = self.files.query_row([run], |r| r.get(0)).optional()?;
            let files = text.and_then(|text| squeal_json::parse(&text).ok());
            let sets = |v: &Value| {
                let sets = v.get("sets")?.as_array()?.iter();
                let sets = sets.filter_map(|s| s.as_str().map(str::to_owned));
                Some((TestFileRef::from_json(v)?, sets.collect()))
            };
            let files = files.as_ref().map_or(&[][..], items);
            let files = files.iter().filter_map(sets).collect();
            self.runs.insert(run.into(), files);
        }
        Ok(&self.runs[run])
    }

    /// As the daemon asks of an import, `imported.rs`.
    fn gave(&mut self, import: &str, file: &TestFileRef, key: &str) -> Result<bool> {
        let Some(given) = &mut self.given else {
            return Ok(false);
        };
        let at = params![import, file.project, file.path, key];
        let header: Option<String> = given.query_row(at, |r| r.get(0)).optional()?;
        let header = header.and_then(|h| parse(&h).ok());
        Ok(header.is_some_and(|h| {
            h["keyFormat"].as_i64() == Some(KEY_FORMAT_VERSION)
                && h[WHOLE_SETS].as_bool() == Some(true)
        }))
    }

    fn whole(&mut self, file: &TestFileRef, key: &str) -> Result<bool> {
        let rows = self.rows.query_map([key, &file.project, &file.path], |r| {
            let kind: String = r.get(0)?;
            let name = (kind == "test").then(|| r.get::<_, String>(1));
            Ok(((kind, name.transpose()?, r.get::<_, String>(2)?), r.get(3)?))
        })?;
        let (rows, runs): (Vec<_>, BTreeSet<String>) = rows
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .unzip();
        let [run] = &runs.into_iter().collect::<Vec<_>>()[..] else {
            return Ok(false);
        };
        if run.starts_with("import:") {
            let own = rows.iter().any(|(kind, ..)| kind == "file");
            return Ok(own && rows.len() > 1 && self.gave(run, file, key)?);
        }
        let digest = squeal_store::result_set::digest(key, rows);
        let sets = self.sets(run)?.get(file);
        Ok(sets.is_some_and(|sets| sets.contains(&digest)))
    }
}

/// With `WHOLE_SETS` in the header, each other set is left out.
/// One snapshot. Absolute paths in a file omit it; project-wide ones refuse
/// the entire export rather than leaking machine-local names into the bundle.
pub fn export_results(
    store: &ScratchStore,
    worktree: &str,
    header: &Value,
) -> Result<ExportedResults> {
    from_connection(store.connection(), worktree, header)
}

pub(super) fn from_connection(
    conn: &Connection,
    worktree: &str,
    header: &Value,
) -> Result<ExportedResults> {
    let db = conn.unchecked_transaction()?;
    let mut by_file = rows(&db, worktree)?;
    let mut q = db.prepare(
        "SELECT project,path,key,pending FROM test_file_keys
        WHERE worktree_id=? ORDER BY project,path",
    )?;
    let mut keys = q.query([worktree])?;
    let linked = "SELECT root FROM worktrees WHERE id=?";
    let linked = db.query_row(linked, [worktree], |r| r.get::<_, String>(0));
    let linked = (linked.optional()?).is_some_and(|r| Path::new(&r).join(GIT_ENTRY).is_file());
    let mut recorded = (header[WHOLE_SETS].as_bool() == Some(true))
        .then(|| Recorded::new(&db))
        .transpose()?;
    let mut shared = lists::Shared::default();
    let mut projects = HashSet::new();
    let (mut files, mut results, mut omitted) = (vec![], vec![], vec![]);
    let (mut keyed, mut no_key, mut no_result, mut failed) = (0, 0, 0, 0);
    while let Some(k) = keys.next()? {
        let key: Option<String> = k.get(2)?;
        if key.is_none() || k.get::<_, Option<String>>(3)?.is_some() {
            no_key += 1;
            continue;
        }
        keyed += 1;
        let id = TestFileRef::new(k.get::<_, String>(0)?, k.get::<_, String>(1)?);
        let Some(rows) = by_file.remove(&id) else {
            no_result += 1;
            continue;
        };
        if let Some(recorded) = &mut recorded
            && !recorded.whole(&id, key.as_deref().unwrap_or_default())?
        {
            no_result += 1;
            continue;
        }
        if rows.iter().any(|r| r["outcome"] == "fail") {
            failed += 1;
            continue;
        }
        let mut file = object! {"project"=>&id.project,"path"=>&id.path,"key"=>key,
        "closure"=>lists::stored(&db,&id)?,"observed"=>shared.observed(&db,&id)?};
        if git_looks::unsaid(&file) && !unsure(&db, &file, linked)? {
            say_git_kind(&mut file);
        }
        if let Some(path) = absolute_in(&file, &rows) {
            omitted.push(object! {"testFile"=>id.json(),"path"=>path});
        } else {
            projects.insert(id.project);
            files.push(file);
            results.extend(rows);
        }
    }
    let envs = environment::local(&db, worktree)?
        .into_iter()
        .filter(|e| projects.contains(text(&e["project"])))
        .collect::<Vec<_>>();
    let mut startup = vec![];
    for project in sorted_unique(projects) {
        if let Some(paths) = lists::startup(&db, &project)? {
            startup.push(object! {"project"=>project,"paths"=>paths});
        }
    }
    let project_paths = startup
        .iter()
        .flat_map(|s| items(&s["paths"]).iter().map(text))
        .chain(
            envs.iter()
                .flat_map(|e| items(&e["descriptor"]["files"]).iter().map(|f| text(&f[0]))),
        );
    if let Some(p) = project_paths.into_iter().find(|p| absolute(p)) {
        return Err(format!("squeal export: refuses to write an absolute path: {p}").into());
    }
    let counts = object! {"keyed"=>keyed,"testFiles"=>files.len() as i64,"results"=>results.len() as i64,
    "noKey"=>no_key,"noResult"=>no_result,"failed"=>failed,"absolute"=>omitted.len() as i64};
    let bundle = object! {"format"=>"squeal-results/1","header"=>header.clone(),"environments"=>envs,
    "testFiles"=>files,"observedStartup"=>startup,"results"=>results};
    Ok(ExportedResults {
        bundle,
        counts,
        absolute: omitted,
    })
}
