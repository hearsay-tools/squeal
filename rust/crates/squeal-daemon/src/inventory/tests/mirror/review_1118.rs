//! Independent review probe, temporary branch only.
use super::*;
use rusqlite::types::Value;
use std::io::Write;

pub(super) fn out(db: &Connection, sql: &str) -> String {
    let mut q = db.prepare(sql).unwrap();
    let n=q.column_count();
    let rows=q.query_map([], |r| (0..n).map(|i|r.get::<_,Value>(i)).collect::<Result<Vec<_>>>() ).unwrap();
    format!("{:?}",rows.collect::<Result<Vec<_>>>().unwrap())
}
pub(super) fn puball(s:&mut Store, i:&Inventory) {
    let tx=s.db.transaction().unwrap();
    i.prepare(&tx,0,parts::far()).unwrap();tx.commit().unwrap();
    s.publish(i);
}
fn triggers(s:&Store) {
    s.db.execute_batch("CREATE TABLE IF NOT EXISTS review_counts(name TEXT)").unwrap();
    for t in ["test_files","test_file_list_walks","test_file_imports","test_file_keys","meta"] {
        for op in ["INSERT","UPDATE","DELETE"] {
            s.db.execute_batch(&format!("CREATE TEMP TRIGGER c_{t}_{op} AFTER {op} ON main.{t} BEGIN INSERT INTO review_counts VALUES('{t}'); END")).unwrap();
        }
    }
}
fn random_store() -> Store {
    let Ok(path)=std::env::var("REVIEW_SHARED_DB") else {return Store::new();};
    let dir=tempfile::tempdir().unwrap();
    let open=|| {let db=Connection::open(&path).unwrap();db.busy_timeout(std::time::Duration::from_secs(10)).unwrap();db};
    let mut db=open();{let tx=db.transaction().unwrap();crate::writer::review_complete(&tx).unwrap();tx.commit().unwrap();}db.execute_batch("CREATE TABLE IF NOT EXISTS review_counts(name TEXT);DELETE FROM review_counts;").unwrap();
    let tables=db.prepare("SELECT name FROM sqlite_master WHERE type='table'").unwrap().query_map([],|r|r.get::<_,String>(0)).unwrap().collect::<Result<Vec<_>>>().unwrap();
    for table in tables {
        let has=db.prepare(&format!("PRAGMA table_info({table})")).unwrap().query_map([],|r|r.get::<_,String>(1)).unwrap().any(|r|r.unwrap()=="project");
        if has {db.execute(&format!("DELETE FROM {table} WHERE project='review-random'"),[]).unwrap();}
    }
    let other=open();forget();Store{db,other,_dir:dir}
}
fn random_listing(name:&str)->Inventory {
    let mut t=listing(name,4);
    let project=t.projects.remove("app").unwrap();t.projects.insert("review-random".into(),project);t.projects.get_mut("review-random").unwrap().descriptor=r#"{"project":"review-random","runnerName":"vitest"}"#.into();
    t.files=t.files.into_iter().map(|(f,r)|(TestFileRef::new("review-random",f.path),r)).collect();t
}
fn random_file(i:usize)->TestFileRef {TestFileRef::new("review-random",format!("t{i}"))}
fn recode(s:&Store,level:u8) {
    let mut q=s.other.prepare("SELECT project,path,key,imports FROM test_file_imports WHERE project='review-random'").unwrap();
    let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Vec<u8>>(3)?))).unwrap().collect::<Result<Vec<_>>>().unwrap();drop(q);
    for (p,f,k,bytes) in rows {let raw=miniz_oxide::inflate::decompress_to_vec(&bytes).unwrap();let next=miniz_oxide::deflate::compress_to_vec(&raw,level);s.other.execute("UPDATE test_file_imports SET imports=? WHERE project=? AND path=? AND key=?",rusqlite::params![next,p,f,k]).unwrap();}
}
#[test]
fn review_random_1000() {
    let path=std::env::var("REVIEW_TRACE").unwrap();
    let mut log=std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut dice=1u64; let mut roll=|n:usize| {dice^=dice<<13;dice^=dice>>7;dice^=dice<<17;(dice%n as u64) as usize};
    let names=["a","b","c","d","e","f"];
    for seed in 0..1000 {
        let n=2+roll(5); let mut s=random_store();triggers(&s);
        let mut trees:Vec<_>=names[..n].iter().map(|name|random_listing(name)).collect();
        for (i,t) in trees.iter_mut().enumerate() {
            // Old Rust level 6, stable-style level 0 and new level 3 packs share the store.
            for (f,r) in &mut t.files {let packed=r.walk.as_ref().unwrap();let raw=miniz_oxide::inflate::decompress_to_vec(&packed.bytes).unwrap();let level=[0,6,3][(i+f.path.as_bytes()[1] as usize)%3];r.walk=Some(Arc::new(Packed{hash:packed.hash.clone(),bytes:miniz_oxide::deflate::compress_to_vec(&raw,level)}));}
            puball(&mut s,t);
        }
        for step in 0..60 {
            if seed==500 && step==30 && std::env::var("REVIEW_READY").is_ok() {
                log.flush().unwrap();drop(s);forget();
                std::fs::write(std::env::var("REVIEW_READY").unwrap(),"seed=500 step=30 connections=closed").unwrap();
                let done=std::env::var("REVIEW_DONE").unwrap();let end=Instant::now()+std::time::Duration::from_secs(180);
                while !std::path::Path::new(&done).exists() {assert!(Instant::now()<end,"stable handshake timed out");std::thread::sleep(std::time::Duration::from_millis(100));}
                // Reopen without purging this series. The stable process committed in between.
                let dir=tempfile::tempdir().unwrap();let path=std::env::var("REVIEW_SHARED_DB").unwrap();let db=Connection::open(&path).unwrap();let other=Connection::open(&path).unwrap();
                s=Store{db,other,_dir:dir};triggers(&s);
                eprintln!("STABLE HANDSHAKE {}",std::fs::read_to_string(done).unwrap());
            }
            let who=roll(n);let f=roll(4);let op=if step<14 {step} else {roll(14)};
            let t=&mut trees[who];t.at=10000+step as i64;t.revision+=1;
            let tx=s.db.transaction().unwrap();
            match op {
                0=>{},
                1=>{ let v=roll(8);let r=t.files.get_mut(&random_file(f)).unwrap();r.key=Some(format!("k{f}v{v}"));r.paths=format!(r#"["dep{v}","t{f}"]"#).into(); },
                2=>{t.files.get_mut(&random_file(f)).unwrap().key=Some(format!("rekey{step}"));},
                3=>{t.files.get_mut(&random_file(f)).unwrap().key=Some(format!("k{f}"));t.files.get_mut(&random_file(f)).unwrap().paths=format!(r#"["a","t{f}"]"#).into();},
                4=>{results::invalidate(&tx,&t.worktree,None).unwrap();},
                5=>{while !crate::service::removal::review_remove_keys(&tx,&t.worktree).unwrap() {}},
                6|7=>{forget();},
                8=>{tx.execute("INSERT OR REPLACE INTO meta VALUES('foreign',?)",[step.to_string()]).unwrap();},
                9=>{mirror::age();},
                10=>{let r=t.files.get_mut(&random_file(f)).unwrap();r.key=None;r.walk=None;},
                11=>{t.projects.get_mut("review-random").unwrap().hash=format!("env{step}");for (f,r) in &mut t.files {r.key=Some(format!("env{step}{}",f.path));}},
                12|13=>{},
                _=>unreachable!()
            }
            tx.commit().unwrap();
            if op==12 {recode(&s,0);} if op==13 {recode(&s,6);}
            if !matches!(op,4|5|6) {puball(&mut s,t);}
            if op==9 {let tx=s.db.transaction().unwrap();t.sweep_all(&tx).unwrap();tx.commit().unwrap();}
            let raw=out(&s.db,"SELECT project,path,closure_paths,updated_by,updated_at FROM test_files WHERE project='review-random' ORDER BY 1,2");
            let keys=out(&s.db,"SELECT worktree_id,project,path,key,revision,pending FROM test_file_keys WHERE project='review-random' ORDER BY 1,2,3");
            let normalized=out(&s.db,"SELECT t.project,t.path,t.closure_paths,t.complete,t.method,w.key,w.walk_hash,w.list_updated_by=t.updated_by,w.list_updated_at=t.updated_at,w.recorded_at=t.updated_at FROM test_files t LEFT JOIN test_file_list_walks w USING(project,path) WHERE t.project='review-random' ORDER BY 1,2");
            let trusts=out(&s.db,"SELECT k.worktree_id,k.project,k.path,coalesce(k.key IS NOT NULL AND (t.updated_by=k.worktree_id OR p.key=k.key),0),coalesce(t.updated_by=k.worktree_id OR p.key=k.key,0) FROM test_file_keys k LEFT JOIN test_files t USING(project,path) LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=k.project AND p.path=k.path WHERE k.project='review-random' ORDER BY 1,2,3");
            let bound=out(&s.db,"SELECT w.project,w.path,w.key,w.walk_hash FROM test_file_list_walks w JOIN test_files t USING(project,path) WHERE t.project='review-random' AND w.list_updated_at=t.updated_at AND w.list_updated_by=t.updated_by ORDER BY 1,2");
            let counts=out(&s.db,"SELECT name,count(*) FROM review_counts GROUP BY name ORDER BY name");
            writeln!(log,"{seed}\t{step}\t{op}\t{who}\t{normalized}\t{keys}\t{trusts}\t{bound}\t{counts}\t{raw}").unwrap();
        }
    }
}

#[test]
fn review_guards() {
    for damage in [
        "UPDATE test_files SET closure_paths='[]'",
        "UPDATE test_file_imports SET imports=x'0102'",
        "UPDATE test_file_imports SET environment='changed'",
        "UPDATE test_file_list_walks SET key='changed';UPDATE test_file_keys SET key='changed' WHERE worktree_id='a'",
        "UPDATE test_file_list_walks SET walk_hash='changed'",
        "UPDATE test_file_keys SET key='changed' WHERE worktree_id='a'",
        "UPDATE test_file_keys SET key=NULL WHERE worktree_id='a'",
        "INSERT INTO test_file_list_package_views VALUES('app','t0','[]','old')",
        "INSERT INTO test_file_own_walks VALUES('a','app','t0','k0','old',777)",
        "UPDATE test_files SET updated_at=1",
        "UPDATE test_file_list_walks SET list_updated_at=1",
        "UPDATE test_file_list_walks SET recorded_at=1",
        "UPDATE test_file_list_walks SET list_updated_by='wrong'",
    ] {
        let mut s=Store::new();let a=listing("a",1);let mut b=listing("b",1);b.at=999;
        puball(&mut s,&a);s.other.execute_batch(damage).unwrap();forget();puball(&mut s,&b);
        let raw=out(&s.db,"SELECT t.updated_by,t.updated_at,w.list_updated_by,w.list_updated_at,w.recorded_at,w.key FROM test_files t LEFT JOIN test_file_list_walks w USING(project,path)");
        eprintln!("GUARD {damage}: {raw}");
        let writer:String=s.db.query_row("SELECT updated_by FROM test_files",[],|r|r.get(0)).unwrap();
        assert_eq!(writer,"b","{damage}");
        assert_eq!(s.count("SELECT count(*) FROM test_file_list_package_views"),0);
        if damage.contains("test_file_imports") {assert_eq!(s.count("SELECT count(*) FROM test_file_list_walks"),0);}
        else {assert_eq!(s.count("SELECT count(*) FROM test_files t JOIN test_file_list_walks w USING(project,path) WHERE t.updated_by=w.list_updated_by AND t.updated_at=w.list_updated_at AND t.updated_at=w.recorded_at"),1);}
    }
}

#[test]
fn review_guards_warm() {
    for key in [Some("different"),None] {
        let mut s=Store::new();let a=listing("a",1);let mut b=listing("b",1);b.at=999;
        puball(&mut s,&a);puball(&mut s,&b);
        // Same writer connection; closure marker and mirror stay intact.
        s.db.execute("UPDATE test_file_keys SET key=? WHERE worktree_id='a'",[key]).unwrap();
        puball(&mut s,&b);
        let writer:String=s.db.query_row("SELECT updated_by FROM test_files",[],|r|r.get(0)).unwrap();
        assert_eq!(writer,"b","lost owner key {key:?}");
    }
    let mut s=Store::new();let a=listing("a",1);let mut b=listing("b",1);
    puball(&mut s,&a);puball(&mut s,&b);
    b.files.get_mut(&file(0)).unwrap().key=None;
    puball(&mut s,&b);
    assert_eq!(s.count("SELECT count(*) FROM test_file_list_walks"),0,"NULL publisher key cannot bind");
}

#[test]
fn review_guards_cold_owner_rekeys() {
    let mut s=Store::new();let a=listing("a",1);
    puball(&mut s,&a);
    s.other.execute_batch("UPDATE test_file_list_walks SET key='changed'; UPDATE test_file_keys SET key='changed' WHERE worktree_id='a'").unwrap();
    forget();puball(&mut s,&a);
    assert_eq!(s.count("SELECT count(*) FROM test_file_list_walks WHERE key='k0'"),1,"a returning producer must bind the walk of this publication");
}
