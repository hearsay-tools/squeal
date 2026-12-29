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
    assert_eq!(more, 3);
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
        from += RESULTS.take(&tx, &due[from..], cutoff, ROWS).unwrap();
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
    assert!(TEXTS.take(&tx, &due, now, ROWS).unwrap() <= ROWS);
    // A slow write halves the next one, down to a quarter.
    let after = |now, ms| most(now, Duration::from_millis(ms));
    let all = [after(256, 60), after(64, 60), after(128, 9), after(256, 9)];
    assert_eq!(all, [128, 64, 256, 256]);
}

/// Whatever a store holds, the rule of one key reads a large table by searches.
#[test]
fn no_rule_reads_a_whole_table_for_one_key() {
    const SMALL: [&str; 9] = [
        "CONSTANT",
        "3",
        "p",
        "g",
        "w",
        "o",
        "worktrees",
        "imports",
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
use rusqlite::{Connection,TransactionBehavior,OpenFlags,StatementStatus};
fn clock() -> (u64, f64, Instant) {
 let io = fs::read_to_string("/proc/self/io").unwrap();
 let reads=io.lines().find(|l|l.starts_with("syscr:")).unwrap()[7..].parse().unwrap();
 let cpu=rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
 (reads,cpu.tv_sec as f64 + cpu.tv_nsec as f64/1e9,Instant::now())
}
fn cost(t:(u64,f64,Instant))->String {
 let (r,c,now)=clock();format!("reads={} cpu={:.4} wall={:.4}",r-t.0,c-t.1,(now-t.2).as_secs_f64())
}
fn scalar(db:&Connection,s:&str)->i64 {db.query_row(s,[],|r|r.get(0)).unwrap()}
fn clauses(db:&Connection) {
 let keys=db.prepare("SELECT DISTINCT key FROM results ORDER BY key LIMIT 1024").unwrap().query_map([],|r|r.get(0)).unwrap().collect::<Result<Vec<String>>>().unwrap();
 for (i,c) in RESULTS.due.split("\n        AND ").chain([RESULTS.due]).enumerate(){
 let q=format!("SELECT ({c})");
 let mut explain=db.prepare(&format!("EXPLAIN QUERY PLAN {q}")).unwrap();
 for line in explain.query_map((6600,"[]","key"),|r|r.get::<_,String>(3)).unwrap(){println!("plan {i} {}",line.unwrap())}
 let mut query=db.prepare(&q).unwrap();
 let t=clock(); let mut steps=0; let mut yes=0;
 for k in &keys {
 yes+=query.query_row((6600,"[]",k),|r|r.get::<_,i64>(0)).unwrap();steps+=query.reset_status(StatementStatus::VmStep) as i64;
 }
 println!("clause {i} {} keys yes={yes} steps={steps} {}",keys.len(),cost(t));
 }
}
fn sweep(db:&mut Connection,path:&str,cut:i64){
 let start=clock();
 for rule in [&RESULTS,&TEXTS,&RUNS,&CHECKPOINTS,&CHECKS,&IMPORTS]{
 let prior=db.total_changes();let mut last=None; let mut rows=ROWS; let mut holds=vec![]; let mut writes=0; let mut wcpu=0.;let mut maxbody=Duration::ZERO;let mut nkeys=0; let t=clock();
 loop {
 let [mut keys,due]={
 let mut r=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();let tx=r.transaction().unwrap();
 let found=rule.page(&tx,last.as_ref(),cut,PAGE).unwrap();tx.commit().unwrap();found};
 nkeys+=keys.len(); let mut from=0;
 while from<due.len(){let w=clock();let tx=db.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
 from+=rule.take(&tx,&due[from..],cut,rows).unwrap();maxbody=maxbody.max(w.2.elapsed());tx.commit().unwrap();let (r,c,end)=clock();writes+=r-w.0;wcpu+=c-w.1;holds.push(end-w.2);rows=most(rows,end-w.2);}
 last=keys.pop();if last.is_none(){break;}
 }
 holds.sort();println!("rule {} keys={} removed={} {} write_reads={} write_cpu={:.4} transactions={} p99={:?} max={:?} maxbody={:?}",rule.table,nkeys,db.total_changes()-prior,cost(t),writes,wcpu,holds.len(),holds.get(holds.len()*99/100),holds.last(),maxbody);
 }
 println!("sweep {}",cost(start));
}
#[test]
#[ignore]
fn probe_aging(){
 scale();fuzz();
 for cache in [2000,16384]{
 let path=if cache==2000{"/tmp/aged.db"}else{"/tmp/aged-big.db"};fs::copy("/tmp/seed.db",path).unwrap();let mut db=Connection::open(path).unwrap();db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864; PRAGMA foreign_keys=ON").unwrap();
 db.execute_batch(&format!("PRAGMA cache_size=-{cache}")).unwrap();
 println!("db pages={} cache={} rows={} indexes={}",scalar(&db,"PRAGMA page_count"),scalar(&db,"PRAGMA cache_size"),scalar(&db,"SELECT count(*) FROM results"),scalar(&db,"SELECT count(*) FROM pragma_index_list('results')"));
 clauses(&db); sweep(&mut db,path,6600);sweep(&mut db,path,6600);
 }
}
fn scale(){
 let (f,now)=filled(); let db=open(&f,Main);
 for n in [1,10,100,1000,10000]{
 db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<?) INSERT OR IGNORE INTO results SELECT 1,'other '||i,'pass',1,NULL,NULL,NULL,NULL,NULL,'w',1,NULL,0,'r',?+i,1 FROM n",(n,now)).unwrap();
 for (i,rule) in [&BEFORE,&RESULTS].iter().enumerate(){
 let mut ask=db.prepare(&format!("SELECT ({})",rule.due)).unwrap();
 for k in ["keep: one row is the newest on main","other 1"]{
 let t=clock(); for _ in 0..10 {ask.query_row((now+10001,"[]",k),|r|r.get::<_,bool>(0)).unwrap();}
 println!("scale n={n} rule={i} key={k} steps={} 10x {}",ask.reset_status(StatementStatus::VmStep)/10,cost(t));
 }
 }
 }
}
fn prune(db:&mut Connection,rule:&Rule,cutoff:i64){
 let mut last=None;
 loop {
 let [mut keys,due]=rule.page(&db.transaction().unwrap(),last.as_ref(),cutoff,17).unwrap();
 let mut from=0;
 while from<due.len(){let tx=db.transaction().unwrap();from+=rule.take(&tx,&due[from..],cutoff,11).unwrap();tx.commit().unwrap();}
 last=keys.pop();if last.is_none(){break;}
 }
}
fn fuzz(){
 let mut removed=0;
 for i in 0..240 {
 let p=format!("/tmp/fuzz{i}.db");let old=format!("/tmp/compare{i}.db");fs::copy(&p,&old).unwrap();
 let mut db=Connection::open(p).unwrap(); let mut b=Connection::open(&old).unwrap();
 for r in [&mut db,&mut b]{r.execute_batch("PRAGMA synchronous=NORMAL").unwrap();}
 let cutoff=3+i%9;
 prune(&mut b,&BEFORE,cutoff); drop(b);
 prune(&mut db,&RESULTS,cutoff);
 removed+=db.total_changes();
 db.execute("ATTACH ? AS old",[&old]).unwrap();
 for (x,y) in [("main","old"),("old","main")] {
 let q=format!("SELECT count(*) FROM (SELECT rowid,* FROM {x}.results EXCEPT SELECT rowid,* FROM {y}.results)");
 assert_eq!(scalar(&db,&q),0,"seed {i}");
 }
 let before=db.total_changes();prune(&mut db,&RESULTS,cutoff);assert_eq!(db.total_changes(),before);
 }
 println!("equal: 240 stores, {removed} rows removed, repeated sweep removed 0");
}
