//! D15: the clone's Run is whole-file only. Project the stored checks at this
//! worktree's current key; never manufacture a focused run or a passing verdict.
use super::*;
use squeal_states::model::{CheckId, Kind};
use squeal_store::{Snapshot, StoreError};
use squeal_text::{
    check::format_check,
    words::plural,
    work::{focused::focused_check_lines, focused_views::FocusedCheck},
};

fn printed(id: &CheckId) -> String {
    let id = squeal_text::check::CheckId::decode(&id.json(), "check").expect("typed check id");
    format_check(&id).to_string_lossy().into_owned()
}

pub(super) fn project(
    db: &Snapshot<'_>,
    wt: &str,
    files: &[selection::File],
    checks: &[String],
) -> Result<Option<Value>, StoreError> {
    if checks.is_empty() {
        return Ok(None);
    }
    let named = files.iter().filter(|f| f.named);
    let prefixes = named
        .clone()
        .map(|f| {
            printed(&CheckId {
                kind: Kind::Test,
                project: f.row.test_file.project.clone(),
                test_path: f.row.test_file.path.clone(),
                full_name: Some(String::new()),
            })
        })
        .collect::<Vec<_>>();
    let mut texts = vec![];
    for input in checks {
        let t = prefixes
            .iter()
            .find_map(|p| input.strip_prefix(p).filter(|s| !s.is_empty()))
            .unwrap_or(input)
            .to_owned();
        if !texts.contains(&t) {
            texts.push(t)
        }
    }
    let mut entries = vec![];
    for f in named {
        let file = &f.row.test_file;
        let mut entry = object! {
            "project"=>&file.project, "path"=>&file.path, "source"=>Value::Null,
            "reason"=>"the clone daemon runs whole files only", "key"=>f.row.key.clone(),
            "revision"=>Value::Null, "texts"=>texts.clone(), "runId"=>Value::Null,
            "durationMs"=>Value::Null, "end"=>Value::Null, "startedAt"=>Value::Null,
            "matched"=>Value::Null, "collected"=>Value::Null, "checks"=>Value::Array(vec![]),
            "more"=>0, "count"=>Value::Null
        };
        if f.state == Validity::Current
            && let Some(key) = &f.row.key
        {
            stored(db, wt, file, key, &texts, &mut entry)?;
        }
        entries.push(entry);
    }
    Ok(Some(object! {"texts"=>texts,"testFiles"=>entries}))
}

fn stored(
    db: &Snapshot<'_>,
    wt: &str,
    file: &squeal_store::repos::TestFileRef,
    key: &str,
    texts: &[String],
    entry: &mut Value,
) -> Result<(), StoreError> {
    const CHECKS: &str = "SELECT c.kind,c.full_name,r.outcome,r.duration_ms,
        r.location_path,r.location_line,r.location_column,s.summary,r.run_id,r.revision
        FROM results r JOIN checks c ON c.id=r.check_id JOIN known_states s ON s.check_id=c.id
        WHERE r.key=?1 AND c.project=?2 AND c.test_path=?3 AND s.worktree_id=?4
          AND s.validity='current' AND s.outcome=r.outcome AND s.fingerprint IS r.fingerprint
        ORDER BY c.kind,c.full_name";
    let mut query = db.connection().prepare(CHECKS).map_err(|e| db.error(e))?;
    let mut rows = query
        .query(rusqlite::params![key, file.project, file.path, wt])
        .map_err(|e| db.error(e))?;
    let mut checks = vec![];
    let (mut collected, mut failed) = (0, 0);
    let mut origin = None;
    while let Some(row) = rows.next().map_err(|e| db.error(e))? {
        let get = |idx| row.get::<_, String>(idx).map_err(|e| db.error(e));
        let run = get(8)?;
        let revision = row.get::<_, i64>(9).map_err(|e| db.error(e))?;
        if origin.get_or_insert((run.clone(), revision)) != &(run, revision) {
            return Ok(());
        }
        let Some(kind) = Kind::of(&get(0)?) else {
            return Ok(());
        };
        let name = get(1)?;
        let outcome = get(2)?;
        if kind == Kind::Test {
            collected += 1;
            if !texts.iter().any(|t| name.contains(t)) {
                continue;
            }
        } else if outcome != "fail" {
            continue;
        }
        failed += i64::from(outcome == "fail");
        let check = CheckId {
            kind,
            project: file.project.clone(),
            test_path: file.path.clone(),
            full_name: (kind == Kind::Test).then_some(name),
        };
        let location = match row.get::<_, Option<String>>(4).map_err(|e| db.error(e))? {
            Some(path) => {
                object! {"path"=>path,"line"=>row.get::<_,i64>(5).map_err(|e|db.error(e))?,"column"=>row.get::<_,i64>(6).map_err(|e|db.error(e))?}
            }
            None => Value::Null,
        };
        let duration = row.get::<_, f64>(3).map_err(|e| db.error(e))?;
        let summary = row.get::<_, Option<String>>(7).map_err(|e| db.error(e))?;
        checks.push(object! {
            "check"=>check.json(), "name"=>printed(&check), "outcome"=>outcome,
            "durationMs"=>duration, "summary"=>summary, "location"=>location
        });
    }
    if let Some((run, revision)) = origin {
        let total = checks.len() as i64;
        insert(entry, "source", "stored");
        insert(entry, "revision", revision);
        insert(entry, "runId", run);
        insert(entry, "matched", total);
        insert(entry, "collected", collected);
        insert(entry, "checks", checks);
        insert(
            entry,
            "count",
            object! {"failed"=>failed,"total"=>total,"atLeast"=>false},
        );
    }
    Ok(())
}

pub(super) fn lines(focus: &Value, lines: &mut Vec<String>) -> i64 {
    let mut failed = 0;
    for file in list(&focus["testFiles"]) {
        let count = &file["count"];
        let found = if count.is_null() {
            "no current stored result".to_owned()
        } else {
            failed += n(&count["failed"]);
            format!(
                "{} of {} failed in the stored result",
                n(&count["failed"]),
                plural(n(&count["total"]) as f64, "selected check")
            )
        };
        lines.push(format!(
            "Focused: {}: {}; {found}",
            s(&file["path"]),
            s(&file["reason"])
        ));
        let checks = list(&file["checks"])
            .iter()
            .filter_map(|v| FocusedCheck::decode(v, "check").ok())
            .collect::<Vec<_>>();
        lines.extend(
            focused_check_lines(&checks, 0., "  ")
                .iter()
                .map(|v| v.to_string_lossy().into_owned()),
        );
    }
    failed
}
