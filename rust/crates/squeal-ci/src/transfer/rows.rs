//! D5 provenance. An import's first placement is immutable for old readers;
//! other placements get derived identities, not updates to that first key.
use super::*;

type Identities = HashMap<TestFileRef, Option<String>>;
type Outcomes = HashMap<TestFileRef, RekeyOutcome>;
pub(super) fn list_hash(paths: &[String]) -> String {
    sha256_text(&to_string(&sorted_unique(paths).into()))[..32].to_owned()
}
struct Placement<'a> {
    key: &'a str,
    env: &'a str,
    closure: String,
    observed: String,
}
impl<'a> Placement<'a> {
    fn new(key: &'a str, env: &'a str, paths: Option<&[String]>, observed: &Value) -> Self {
        let taken: HashSet<_> = strings(&observed["observed"]).into_iter().collect();
        let closure = paths
            .map(|list| {
                let keep = list
                    .iter()
                    .filter(|p| !taken.contains(*p))
                    .cloned()
                    .collect::<Vec<_>>();
                format!("static:{}", list_hash(&keep))
            })
            .unwrap_or_default();
        let mut names = vec![];
        for map in MAPS {
            names.extend(strings(&observed[map]).iter().map(|p| format!("{map}:{p}")));
        }
        Self {
            key,
            env,
            closure,
            observed: list_hash(&names),
        }
    }
    fn write(
        &self,
        db: &Connection,
        import: &str,
        file: &TestFileRef,
        exported: bool,
    ) -> Result<()> {
        let insert = if exported {
            "INSERT OR REPLACE INTO import_exported_files"
        } else {
            "INSERT OR IGNORE INTO import_files"
        };
        let sql = format!(
            "{insert}(import_id,project,path,key,environment,closure,observed)
            VALUES(?,?,?,?,?,?,?)"
        );
        db.execute(
            &sql,
            params![
                import,
                file.project,
                file.path,
                self.key,
                self.env,
                self.closure,
                self.observed
            ],
        )?;
        Ok(())
    }
}
fn identity(
    db: &Connection,
    ids: &[String],
    file: &TestFileRef,
    key: &str,
) -> Result<Option<String>> {
    // Prefer a previous placement of this key even when an earlier slot is free.
    let slot: Option<i64> = db
        .query_row(
            "SELECT i.key FROM json_each(?) i LEFT JOIN import_files f
           ON f.import_id=i.value AND f.project=? AND f.path=?
         WHERE f.key=? OR f.key IS NULL ORDER BY f.key IS NULL, i.key LIMIT 1",
            params![
                to_string(&ids.to_vec().into()),
                file.project,
                file.path,
                key
            ],
            |r| r.get(0),
        )
        .optional()?;
    let Some(i) = slot.map(|i| i as usize) else {
        return Ok(None);
    };
    if i != 0 {
        db.execute(
            "INSERT OR IGNORE INTO import_identities(id,import_id,slot) VALUES(?,?,?)",
            params![ids[i], ids[0], i as i64],
        )?;
    }
    Ok(Some(ids[i].clone()))
}
fn record_rekey(
    db: &Connection,
    worktree: &str,
    import: &str,
    file: &TestFileRef,
    outcome: &RekeyOutcome,
    at: &Placement<'_>,
) -> Result<()> {
    let (list, reason) = match outcome {
        RekeyOutcome::Rekeyed { closure, .. } => (Some(closure), None),
        RekeyOutcome::Refused { refused, list } => (list.as_ref(), Some(*refused)),
    };
    let done = reason.is_none().then_some(at);
    db.prepare(
        "INSERT OR REPLACE INTO import_rekeys
        (worktree_id,import_id,project,path,list,key,environment,closure,observed,refused)
        VALUES(?,?,?,?,?,?,?,?,?,?)",
    )?
    .execute(params![
        worktree,
        import,
        file.project,
        file.path,
        list.map(|l| list_hash(l)).unwrap_or_default(),
        done.map(|p| p.key),
        done.map(|p| p.env),
        done.map(|p| &p.closure),
        done.map(|p| &p.observed),
        reason
    ])?;
    Ok(())
}
pub(super) fn record_files(
    db: &Connection,
    bundle: &Value,
    files: &[Value],
    import: &str,
    here: Option<&Rekeying<'_>>,
    out: &mut Outcomes,
) -> Result<Identities> {
    let envs: HashMap<_, _> = items(&bundle["environments"])
        .iter()
        .map(|e| (text(&e["project"]), text(&e["hash"])))
        .collect();
    let mut ids = vec![import.to_string()];
    for i in 1..8 {
        ids.push(sha256_text(&format!("{import}\nidentity {i}"))[..16].to_owned());
    }
    let mut placed = HashMap::new();
    for f in files {
        let file = id(f);
        let paths = (!f["closure"].is_null()).then(|| strings(&f["closure"]["paths"]));
        let export = Placement::new(
            text(&f["key"]),
            envs.get(file.project.as_str()).copied().unwrap_or_default(),
            paths.as_deref(),
            &f["observed"],
        );
        export.write(db, import, &file, true)?;
        let at = match out.get(&file) {
            Some(RekeyOutcome::Rekeyed {
                key,
                environment,
                closure,
                observed,
            }) => Placement::new(key, environment, Some(closure), observed),
            _ => export,
        };
        let identity = identity(db, &ids, &file, at.key)?;
        if let Some(id) = &identity {
            at.write(db, id, &file, false)?;
        }
        if let (Some(here), Some(outcome)) = (here, out.get(&file)) {
            if identity.is_none()
                && let RekeyOutcome::Rekeyed { closure, .. } = outcome
            {
                let refused = RekeyOutcome::Refused {
                    refused: "list",
                    list: Some(closure.clone()),
                };
                record_rekey(db, here.worktree_id, import, &file, &refused, &at)?;
                out.insert(file.clone(), refused);
            } else {
                record_rekey(db, here.worktree_id, import, &file, outcome, &at)?;
            }
        }
        placed.insert(file, identity);
    }
    if let Some(here) = here
        && !placed.is_empty()
    {
        db.execute(
            "DELETE FROM import_rekeys WHERE worktree_id=? AND import_id<>? AND import_id NOT IN
          (SELECT id FROM imports WHERE id NOT IN (SELECT id FROM import_identities)
           ORDER BY imported_at DESC,id LIMIT 3)",
            [here.worktree_id, import],
        )?;
    }
    Ok(placed)
}

pub(super) fn add_results(
    db: &Connection,
    bundle: &Value,
    o: ImportOptions<'_>,
    ids: &Identities,
    out: &Outcomes,
    counts: &mut ImportCounts,
    clock: &dyn Fn() -> i64,
) -> Result<()> {
    let mut grouped = HashMap::<&str, Vec<(&Value, &str)>>::new();
    let mut order = vec![];
    for r in items(&bundle["results"]) {
        let file = TestFileRef::new(text(&r["project"]), text(&r["testPath"]));
        let identity = match ids.get(&file) {
            Some(None) => continue,
            Some(Some(id)) => id,
            None => o.import_id,
        };
        let key = match out.get(&file) {
            Some(RekeyOutcome::Rekeyed { key, .. }) => key.as_str(),
            _ => text(&r["key"]),
        };
        grouped
            .entry(key)
            .or_insert_with(|| {
                order.push(key);
                Vec::new()
            })
            .push((r, identity));
    }
    let mut held = db.prepare("SELECT 1 FROM results WHERE key=? LIMIT 1")?;
    let mut check = db.prepare(
        "INSERT INTO checks(project,test_path,kind,full_name,templated,first_seen_at)
        VALUES(?,?,?,?,0,?) ON CONFLICT DO NOTHING",
    )?;
    let mut insert = db.prepare(
        "INSERT OR REPLACE INTO results
            (check_id,key,outcome,duration_ms,location_path,location_line,location_column,
             worktree_id,revision,commit_sha,dirty,run_id,recorded_at,last_used_at)
        SELECT id,?,?,?,?,?,?,?,0,?,?,?,?,? FROM checks WHERE project=? AND test_path=? AND kind=? AND full_name=?")?;
    let h = &bundle["header"];
    let mut pending = 0;
    let mut tx = None;
    let mut now = o.now;
    for key in order {
        let rows = &grouped[key];
        // Keep all results at one key in the same transaction, even for a very large file.
        if pending == 0 || pending + rows.len() > 2000 {
            finish(tx)?;
            tx = slice(db)?;
            now = clock();
            pending = 0;
        }
        pending += rows.len();
        if held.exists([key])? {
            counts.already_stored += rows.len();
            continue;
        }
        for (r, identity) in rows {
            let mark = format!("import:{identity}");
            let (project, path, kind) =
                (text(&r["project"]), text(&r["testPath"]), text(&r["kind"]));
            // node:sqlite binds JavaScript strings as replacement-encoded UTF-8.
            let name = r["fullName"]
                .as_js_str()
                .filter(|_| kind == "test")
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
            let loc = &r["location"];
            check.execute(params![project, path, kind, name, now])?;
            counts.results += insert.execute(params![
                key,
                text(&r["outcome"]),
                number(&r["durationMs"]),
                loc["path"].as_js_str().map(|s| s.to_string_lossy()),
                number(&loc["line"]),
                number(&loc["column"]),
                mark,
                h["commit"].as_str(),
                h["dirty"].as_bool(),
                mark,
                now,
                now,
                project,
                path,
                kind,
                name
            ])?;
        }
    }
    finish(tx)
}
