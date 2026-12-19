//! D2: export whole passing files only, in the order of the stored keys.
use super::*;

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
        if rows.iter().any(|r| r["outcome"] == "fail") {
            failed += 1;
            continue;
        }
        let file = object! {"project"=>&id.project,"path"=>&id.path,"key"=>key,
        "closure"=>lists::stored(&db,&id)?,"observed"=>shared.observed(&db,&id)?};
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
