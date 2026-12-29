//! Independent differential generator: copied database, all tables and trigger feed.
use super::*;
use crate::results::{apply, Captured, Change};
use rusqlite::{Connection, types::Value as Cell};
use squeal_engine::outcomes::{Check, End, Provenance, State};
use std::{collections::BTreeMap, time::Duration};

struct R(u64);
impl R {
    fn n(&mut self, n: u64) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % n) as usize }
}
fn rows(db: &Connection, sql: &str) -> Vec<Vec<Cell>> {
    let mut s=db.prepare(sql).unwrap(); let n=s.column_count();
    s.query_map([], |r| (0..n).map(|i|r.get(i)).collect()).unwrap().collect::<Result<_>>().unwrap()
}
fn image(db: &Connection, before: &BTreeMap<String,String>) -> BTreeMap<String,Vec<String>> {
    let tables: Vec<String>=db.prepare("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name").unwrap().query_map([], |r|r.get(0)).unwrap().collect::<Result<_>>().unwrap();
    tables.into_iter().map(|t| {
        let mut contents=rows(db,&format!("SELECT * FROM \"{}\"",t.replace('"',"\"\"")));
        if t=="meta" { for r in &mut contents { if let [Cell::Text(k), Cell::Text(v)] = r.as_mut_slice() { if k.starts_with("states-marker.") && before.get(k)!=Some(v) { *v="<changed>".into(); } } } }
        let mut contents:Vec<_>=contents.iter().map(|r|format!("{r:?}")).collect(); contents.sort(); (t,contents)
    }).collect()
}
fn markers(db:&Connection)->BTreeMap<String,String>{ rows(db,"SELECT key,value FROM meta WHERE key LIKE 'states-marker.%'").into_iter().map(|r|match &r[..]{[Cell::Text(k),Cell::Text(v)] => (k.clone(),v.clone()),_=>panic!()}).collect() }
fn late(wt:&str,p:&str,f:&str,run:&str,outcome:Outcome)->Captured {
    Captured {
        run:Provenance{worktree:wt.into(),run_id:run.into(),revision:3,commit:Some("abc".into()),dirty:true},
        checkpoint_id:None,revision:3,at:50,started_at:40,tier_load:None,log_dir:"/tmp/probe-log".into(),end:End::Completed,
        selection:to_string(&Value::Array(vec![TestFileRef::new(p,f).json()])),asked:vec![],
        changes:vec![Change{file:TestFileRef::new(p,f),key:Some("same".into()),other:None,remote:None,
            states:vec![State{check:Check::File,outcome:Outcome::Pass,duration_ms:Some(1.5),location:None,summary:None,fingerprint:None},
                State{check:Check::Test("case".into()),outcome,duration_ms:Some(3.25),location:None,summary:Some("original".into()),fingerprint:Some("fp".into())}],
            failures:if outcome==Outcome::Fail {HashMap::from([(Check::Test("case".into()), squeal_engine::outcomes::Failure {text:std::sync::Arc::new(squeal_keys::failure::failure_text(Some(&"original".into()), &[]).unwrap()), location:None})])} else {HashMap::new()},transitions:vec![]}],
        not_run:None,unresolved:vec![],keys:(0,vec![])
    }
}
fn setup(db:&mut Connection,r:&mut R,n:usize) {
    let tx=db.transaction().unwrap();
    for (i,p) in ["vitest","node","jest","pytest","group"].iter().enumerate(){
        let runner=["vitest","node","jest","pytest","node"][i];
        tx.execute("INSERT INTO environments VALUES(?,?,1)",params![p,format!("{{\"project\":\"{p}\",\"runnerName\":\"{runner}\"}}")]).unwrap();
        tx.execute("INSERT INTO worktree_environment_hashes VALUES('root',?,?,1)",params![p,p]).unwrap();
    }
    let mut id=9007199254740993_i64;
    for wt in ["root","peer","third"] {
        for i in 0..10 {
            let p=["vitest","node","jest","pytest","group"][i%5]; let f=format!("f{i}.test.js");
            let key=if r.n(3)==0 {Some("same")} else {None};
            let pending=[None,Some("queued"),Some("running"),Some("bogus"),Some("")][r.n(5)];
            tx.execute("INSERT INTO test_file_keys VALUES(?,?,?,?,?,?)",params![wt,p,f,key,n as i64,pending]).unwrap();
            for kind in ["test","file","lint","setup"] {
                // Shared check identity, multiple outcomes, no synthesized membership.
                let c=(if i<3 {100} else {id})+i as i64*4+["test","file","lint","setup"].iter().position(|k|*k==kind).unwrap() as i64;
                tx.execute("INSERT OR IGNORE INTO checks VALUES(?,?,?,?,?,NULL,NULL,NULL,0,1)",params![c,kind,p,f,if kind=="file"{""}else{"case"}]).unwrap();
                let o=["pass","fail","skip","unknown"][r.n(4)]; let v=["current","stale","unknown","pending"][r.n(4)];
                tx.execute("INSERT INTO known_states VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", params![wt,c,o,v,pending,100+n as i64,"old","inherited","third","origin",1.25,"x.js",2,3,"summary","fp"]).unwrap();
            }
        }
        // A state without a file row must not be reclassified.
        id+=100;
        tx.execute("INSERT OR IGNORE INTO checks VALUES(?,'test','missing','orphan.js','orphan',NULL,NULL,NULL,0,1)",[id]).unwrap();
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES(?,?,'fail','current')",params![wt,id]).unwrap();
        id-=100;
    }
    // Real witnessed rows plus damaged, absent and syntactically corrupt witnesses.
    for i in 0..3 {
        let p=["vitest","node","jest"][i]; let f=format!("f{i}.test.js");
        apply(&tx,&late("root",p,&f,&format!("seed-{n}-{i}"),[Outcome::Pass,Outcome::Fail,Outcome::Unknown][r.n(3)])).unwrap();
    }
    tx.execute("INSERT OR REPLACE INTO meta VALUES(?,?)",params![super::super::history::name("root",&TestFileRef::new("pytest","f3.test.js")),"bad:not-json"]).unwrap();
    tx.execute("INSERT INTO meta VALUES('runners:root','[{\"project\":\"retired\",\"runner\":\"old\"}]')",[]).unwrap();
    tx.execute_batch("DELETE FROM review_audit").unwrap();
    tx.commit().unwrap();
}
fn mutate(db:&mut Connection,r:&mut R,seq:usize,step:usize){
    let i=r.n(10); let p=["vitest","node","jest","pytest","group"][i%5]; let f=format!("f{i}.test.js");
    let tx=db.transaction().unwrap();
    match step%7 {
        0=>{ tx.execute("UPDATE test_file_keys SET key=NULL,pending='queued' WHERE worktree_id='root'",[]).unwrap(); },
        1=>{ tx.execute("UPDATE test_file_keys SET key='same',pending=NULL WHERE worktree_id='root' AND project=? AND path=?",params![p,f]).unwrap(); },
        2=>{ tx.execute("UPDATE known_states SET summary=?,duration_ms=?,origin_worktree='foreign' WHERE worktree_id='root' AND check_id IN (SELECT id FROM checks WHERE project=? AND test_path=?)",params![format!("damage-{seq}"),r.n(20) as f64,p,f]).unwrap(); },
        3=>{tx.execute("UPDATE test_file_keys SET pending=? WHERE worktree_id='root' AND project=? AND path=?",params![[None,Some("queued"),Some("running"),Some("")][r.n(4)],p,f]).unwrap();},
        4=>{let j=i%3; let p=["vitest","node","jest"][j]; let f=format!("f{j}.test.js"); apply(&tx,&late("root",p,&f,&format!("seq-{seq}-{step}"),[Outcome::Pass,Outcome::Fail,Outcome::Unknown][r.n(3)])).unwrap();},
        5=>{tx.execute("UPDATE test_file_keys SET key='changed',pending='running' WHERE worktree_id='root' AND project=? AND path=?",params![p,f]).unwrap(); tx.execute("UPDATE known_states SET validity='current' WHERE worktree_id='peer'",[]).unwrap();},
        _=>{tx.execute("DELETE FROM runs WHERE id IN (SELECT id FROM runs LIMIT 1)",[]).unwrap(); tx.execute("UPDATE test_file_keys SET key='same',pending=NULL WHERE worktree_id='root' AND project=? AND path=?",params![p,f]).unwrap();},
    }
    tx.execute_batch("DELETE FROM review_audit").unwrap(); tx.commit().unwrap();
}
#[test]
#[ignore="independent 20,000 random states and seven-step sequences"]
fn independent_all_tables_states_and_sequences(){
    let schema=std::fs::read_to_string(std::env::var("REVIEW_SCHEMA").unwrap()).unwrap(); let schema=schema.split("-- database: code.sqlite").next().unwrap();
    let tmp=tempfile::tempdir().unwrap(); let path=tmp.path().join("source.sqlite");
    let mut seed=R(0x29121a408c01); let mut compared=0; let mut keyed=0; let mut all_null=0; let mut copies=0;
    for n in 0..20_000 {
        // A file-backed source permits independently committed second-connection actions.
        if path.exists(){std::fs::remove_file(&path).unwrap();}
        let mut src=Connection::open(&path).unwrap(); src.execute_batch("PRAGMA journal_mode=MEMORY;PRAGMA synchronous=OFF").unwrap(); src.execute_batch(schema).unwrap();
        src.execute_batch("CREATE TABLE review_audit(wt TEXT,c INTEGER,old_v TEXT,new_v TEXT,old_p TEXT,new_p TEXT); CREATE TRIGGER review_feed AFTER UPDATE ON known_states BEGIN INSERT INTO review_audit VALUES(old.worktree_id,old.check_id,old.validity,new.validity,old.pending_phase,new.pending_phase);END;").unwrap();
        setup(&mut src,&mut seed,n);
        for step in 0..8 {
            if step>0 {
                if step%2==0{let mut other=Connection::open(&path).unwrap();mutate(&mut other,&mut seed,n,step-1);}else{mutate(&mut src,&mut seed,n,step-1);}
            }
            let before=markers(&src); let mut full=Connection::open_in_memory().unwrap();
            rusqlite::backup::Backup::new(&src,&mut full).unwrap().run_to_completion(100,Duration::ZERO,None).unwrap(); copies+=1;
            let has_key=src.query_row("SELECT EXISTS(SELECT 1 FROM test_file_keys WHERE worktree_id='root' AND key IS NOT NULL)",[],|r|r.get::<_,bool>(0)).unwrap();
            let tx=full.transaction().unwrap(); super::super::super::inventory::witness::clear();
            let changes=tx.total_changes(); reclassify(&tx,"root",&[]).unwrap(); let writes=tx.total_changes()-changes; tx.commit().unwrap();
            let tx=src.transaction().unwrap(); super::super::super::inventory::witness::clear();
            let changes=tx.total_changes(); reclassify_partial(&tx,"root").unwrap(); let fast_writes=tx.total_changes()-changes; tx.commit().unwrap();
            assert_eq!(fast_writes,writes,"seed={n} step={step} write-count");
            let actual=image(&src,&before); let expected=image(&full,&before);
            for (table,rows) in &expected {assert_eq!(actual.get(table),Some(rows),"seed={n} step={step} table={table}");}
            compared+=1; if has_key{keyed+=1}else{all_null+=1};
        }
        if (n+1)%1000==0 {eprintln!("A progress sequences={} comparisons={} keyed={} all_null={} database_copies={}",n+1,compared,keyed,all_null,copies);}
    }
    eprintln!("A RESULT random_states=20000 sequences=20000 comparisons={compared} short_path_calls={compared} nonnull_key_calls={keyed} all_null_calls={all_null} copies={copies}");
}
