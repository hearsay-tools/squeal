//! What is too old for the three stores, and what keeps an old row.
use super::super::super::faults::Fixture;
use super::super::tests::open;
use super::*;
use rusqlite::params_from_iter;
use squeal_code_pass::store::{CoverageParts, CoverageRecord, CoverageSource, StoreTx};
use squeal_store::StoreKind::Lint;
use std::collections::BTreeMap;

const NAMES: [(StoreKind, &str, &str); 15] = [
    (Main, "results", "key"),
    (Main, "failure_texts", "id"),
    (Main, "runs", "id"),
    (Main, "checkpoints", "id"),
    (Main, "checks", "full_name"),
    (Main, "imports", "id"),
    (Main, "import_files", "import_id"),
    (Main, "import_exported_files", "import_id"),
    (Main, "import_identities", "id"),
    (Code, "counts", "blob"),
    (Code, "coverage", "result_key"),
    (Code, "coverage_parts", "hash"),
    (Code, "checks", "path"),
    (Lint, "checks", "path"),
    (Lint, "results", "key"),
];

fn names(f: &Fixture) -> BTreeMap<String, Vec<String>> {
    (NAMES.into_iter())
        .map(|(kind, table, name)| {
            let db = open(f, kind);
            let sql = format!("SELECT {name} FROM {table} ORDER BY 1");
            let mut query = db.prepare(&sql).unwrap();
            let rows = query.query_map([], |r| r.get(0)).unwrap();
            let name = format!("{} {table}", kind.file_name());
            (name, rows.map(rusqlite::Result::unwrap).collect())
        })
        .collect()
}

fn filled() -> (Fixture, i64) {
    let f = Fixture::new();
    let now = hooks::now().ok().unwrap();
    let old = now - 8 * DAY;
    let times = |sql: &str| {
        sql.replace("$OLD", &old.to_string())
            .replace("$NEW", &now.to_string())
    };
    let [code, lint] = include_str!("side.sql")
        .split("-- database: lint")
        .collect::<Vec<_>>()[..]
    else {
        panic!()
    };
    let main = include_str!("aging.sql");
    for (kind, sql) in [(Main, main), (Code, code), (Lint, lint)] {
        open(&f, kind).execute_batch(&times(sql)).unwrap();
    }
    let mut code = open(&f, Code);
    let tx = code.transaction().unwrap();
    for (i, (key, at)) in [("due", old), ("keep: live", old), ("keep: new", now)]
        .into_iter()
        .enumerate()
    {
        let record = CoverageRecord {
            sources: vec![CoverageSource {
                path: key.into(),
                blob: "b".into(),
                lines: vec![],
                covered: vec![],
                functions: vec![],
            }],
            unread: vec![],
        };
        (StoreTx::new(&tx).put_parts(key, &CoverageParts::new(&record, 1), at)).unwrap();
        let sql = "UPDATE coverage_parts SET hash=? WHERE id=?";
        tx.execute(sql, (key, i as i64 + 1)).unwrap();
    }
    tx.commit().unwrap();
    (f, now)
}

#[test]
fn what_nothing_uses_goes_by_its_age_and_the_rest_stays() {
    let (f, _) = filled();
    let mut left = names(&f);
    for all in left.values_mut() {
        assert!(all.iter().any(|name| name.starts_with("due")));
        all.retain(|name| name.starts_with("keep"));
    }
    let mut cleaner = Cleaner::new(&f.service);
    for _ in 0..2 {
        cleaner.age().unwrap();
        assert_eq!(names(&f), left);
    }
}

#[test]
fn a_folder_of_a_log_goes_by_its_age_when_no_run_has_it() {
    let (f, now) = filled();
    let runs = tempfile::tempdir().unwrap();
    let old = now - 8 * DAY;
    let all = [
        ("due: no run", old),
        ("gate-due", old),
        ("gate-new", now),
        ("keep: last", old),
    ];
    for (name, at) in all {
        let dir = runs.path().join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("log"), "x").unwrap();
        let at = UNIX_EPOCH + Duration::from_millis(at as u64);
        fs::File::open(dir).unwrap().set_modified(at).unwrap();
    }
    (Cleaner::new(&f.service).logs(runs.path(), now - 7 * DAY)).unwrap();
    let left = fs::read_dir(runs.path()).unwrap();
    let mut left: Vec<_> = left.map(|e| e.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["gate-new", "keep: last"]);
}

/// Between the read that found a set and the write that takes it.
#[test]
fn a_set_that_somebody_uses_again_stays_and_one_goes_as_a_whole() {
    let (f, now) = filled();
    let cutoff = now - 7 * DAY;
    let mut db = open(&f, Main);
    let tx = db.transaction().unwrap();
    let large = "WITH RECURSIVE n(i) AS (SELECT 100 UNION ALL SELECT i+1 FROM n WHERE i<999)
        INSERT INTO results SELECT i,'large','pass',1,NULL,NULL,NULL,NULL,NULL,'w',1,NULL,0,'r',1,1 FROM n";
    tx.execute(large, []).unwrap();
    let [_, due] = RESULTS.page(&tx, None, cutoff, PAGE).unwrap();
    let keys = |due: &[Key]| -> Vec<_> {
        due.iter()
            .map(|k| rusqlite::types::FromSql::column_result((&k[0]).into()).unwrap())
            .collect::<Vec<String>>()
    };
    let all = [
        "due: main has a newer one",
        "due: of a gone worktree",
        "due: unused",
        "large",
    ];
    assert_eq!(keys(&due), all);
    let used = "INSERT INTO test_file_keys(worktree_id,project,path,key,revision)
        VALUES ('w','p','b','due: unused',1)";
    tx.commit().unwrap();
    open(&f, Main).execute(used, []).unwrap();
    let tx = db.transaction().unwrap();
    let more = RESULTS.take(&tx, &due[1..], cutoff, ROWS).unwrap();
    assert_eq!(more, (3, vec![]));
    let [_, left] = RESULTS.page(&tx, None, cutoff, PAGE).unwrap();
    assert_eq!(keys(&left), all[..1]);
    let sql = "SELECT count(*) FROM results WHERE key IN ('due: unused','large')";
    assert_eq!(tx.query_row(sql, [], |r| r.get(0)), Ok(1));
}

/// Another worktree takes a pass over from the rows at its key and from their
/// completed run (032-657). A set without its test rows would read as a pass.
#[test]
fn after_each_write_a_set_is_whole_or_gone_and_its_run_goes_later() {
    let (f, now) = filled();
    let cutoff = now - 7 * DAY;
    let mut db = open(&f, Main);
    let sets = "INSERT INTO runs(rowid,id,worktree_id,revision,test_files,log_dir,started_at,ended_at,end_state)
            VALUES (-1,'whole','w',1,'[]','',1,1,'completed');
        WITH RECURSIVE n(i) AS (SELECT 100 UNION ALL SELECT i+1 FROM n WHERE i<699)
        INSERT INTO results SELECT i,'set '||s.value,'pass',1,NULL,NULL,NULL,NULL,NULL,'w',1,NULL,0,'whole',1,1
            FROM json_each('[1,2,3]') s, n;";
    db.execute_batch(sets).unwrap();
    let [_, due] = (RESULTS.page(&db.transaction().unwrap(), None, cutoff, PAGE)).unwrap();
    let (mut from, mut left) = (0, Vec::<[i64; 3]>::new());
    while from < due.len() {
        let tx = db.transaction().unwrap();
        from += RESULTS.take(&tx, &due[from..], cutoff, ROWS).unwrap().0;
        // Though nothing asks for a run before all results are done.
        RUNS.take(&tx, &[vec!["whole".to_owned().into()]], cutoff, ROWS)
            .unwrap();
        tx.commit().unwrap();
        let sql = "SELECT count(DISTINCT key),count(*),
            (SELECT count(*) FROM runs WHERE id='whole' AND end_state='completed')
            FROM results WHERE key GLOB 'set *'";
        let row = |r: &rusqlite::Row<'_>| Ok([r.get(0)?, r.get(1)?, r.get(2)?]);
        left.push(db.query_row(sql, [], row).unwrap());
    }
    left.dedup();
    assert_eq!(left, [[2, 1200, 1], [1, 600, 1], [0, 0, 0]]);
}

#[test]
fn a_step_ends_after_256_rows() {
    let (f, now) = filled();
    let mut db = open(&f, Main);
    let tx = db.transaction().unwrap();
    let texts = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<400)
        INSERT INTO failure_texts SELECT 'x'||i,'','[]' FROM n";
    tx.execute(texts, []).unwrap();
    // Two of the others have a result.
    let [keys, due] = TEXTS.page(&tx, None, now, PAGE).unwrap();
    assert_eq!([keys.len(), due.len()], [404, 402]);
    // Unless its 50 ms end it before.
    assert!(TEXTS.take(&tx, &due, now, ROWS).unwrap().0 <= ROWS);
    // A slow write halves the next one, down to a quarter.
    let after = |now, ms| most(now, Duration::from_millis(ms));
    let all = [after(256, 60), after(64, 60), after(128, 9), after(256, 9)];
    assert_eq!(all, [128, 64, 256, 256]);
}

/// Whatever a store holds, the rule of one key reads a large table by searches.
#[test]
fn no_rule_reads_a_whole_table_for_one_key() {
    const SMALL: [&str; 8] = [
        "CONSTANT",
        "3",
        "p",
        "g",
        "w",
        "o",
        "worktrees",
        "import_identities",
    ];
    let (f, _) = filled();
    for rule in ALL {
        let db = open(&f, rule.kind);
        let due = format!("SELECT ({})", rule.due);
        for sql in rule.delete.iter().copied().chain([due.as_str()]) {
            let mut plan = db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            let nulls = vec![Cell::Null; plan.parameter_count()];
            let mut lines = plan.query(params_from_iter(nulls)).unwrap();
            while let Some(line) = lines.next().unwrap() {
                let line: String = line.get(3).unwrap();
                let whole = line.strip_prefix("SCAN ").and_then(|l| l.split(' ').next());
                assert!(whole.is_none_or(|t| SMALL.contains(&t)), "{line} in {sql}");
            }
        }
    }
}

#[test]
fn finding_a_newer_main_result_skips_other_worktrees_history() {
    let (f, now) = filled();
    let db = open(&f, Main);
    // The main result stays even with a thousand later runs of the same
    // check elsewhere. One index seek should settle that question.
    db.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<1024)
         INSERT INTO results SELECT 1,'other '||i,'pass',1,NULL,NULL,NULL,NULL,NULL,'w',1,NULL,0,'r',
            ?+i,1 FROM n",
        [now],
    )
    .unwrap();
    let mut ask = db.prepare(&format!("SELECT ({})", RESULTS.due)).unwrap();
    let key = "keep: one row is the newest on main";
    assert_eq!(ask.query_row((now, "[]", key), |r| r.get(0)), Ok(false));
    let steps = ask.get_status(rusqlite::StatementStatus::VmStep);
    assert!(steps < 1024, "{steps} steps for one key");
}

#[test]
fn a_link_in_place_of_runs_never_takes_another_folders_files() {
    let (f, now) = filled();
    let store = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let log = outside.path().join("not a run");
    fs::create_dir(&log).unwrap();
    let runs = store.path().join("runs");
    std::os::unix::fs::symlink(outside.path(), &runs).unwrap();
    Cleaner::new(&f.service).logs(&runs, now + DAY).unwrap();
    assert!(log.is_dir());
}

#[test]
fn a_run_keeps_its_log_until_the_write_that_actually_takes_it() {
    let (f, now) = filled();
    let runs = tempfile::tempdir().unwrap();
    let mut db = open(&f, Main);
    let tx = db.transaction().unwrap();
    let names = ["due", "due: replaced"];
    let keys = names.map(|id| {
        fs::create_dir(runs.path().join(id)).unwrap();
        vec![Cell::Text(id.into())]
    });
    let (_, logs) = RUNS.take(&tx, &keys, now, ROWS).unwrap();
    tx.commit().unwrap();
    // The first has a result, the other is gone despite its young directory.
    assert_eq!(logs, [names[1]]);
    for id in logs {
        remove_log(runs.path(), &id).unwrap();
    }
    assert!(runs.path().join(names[0]).is_dir());
    assert!(!runs.path().join(names[1]).exists());
}

#[path = "aging/cap.rs"]
mod cap;
#[path = "aging/imports.rs"]
mod imports;
