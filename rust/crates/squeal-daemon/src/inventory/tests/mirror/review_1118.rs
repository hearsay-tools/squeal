//! Independent review probe, temporary branch only.
use super::*;
use rusqlite::types::Value;
use std::io::Write;

fn out(db: &Connection, sql: &str) -> String {
    let mut q = db.prepare(sql).unwrap();
    let n=q.column_count();
    let rows=q.query_map([], |r| (0..n).map(|i|r.get::<_,Value>(i)).collect::<Result<Vec<_>>>() ).unwrap();
    format!("{:?}",rows.collect::<Result<Vec<_>>>().unwrap())
}
fn puball(s:&mut Store, i:&Inventory) {
    let tx=s.db.transaction().unwrap();
    i.prepare(&tx,0,parts::far()).unwrap();tx.commit().unwrap();
    s.publish(i);
}
fn triggers(s:&Store) {
    s.db.execute_batch("CREATE TEMP TABLE counts(name TEXT)").unwrap();
    for t in ["test_files","test_file_list_walks","test_file_imports","test_file_keys","meta"] {
        for op in ["INSERT","UPDATE","DELETE"] {
            s.db.execute_batch(&format!("CREATE TEMP TRIGGER c_{t}_{op} AFTER {op} ON main.{t} BEGIN INSERT INTO counts VALUES('{t}'); END")).unwrap();
        }
    }
}
#[test]
fn review_random_1000() {
    let path=std::env::var("REVIEW_TRACE").unwrap();
    let mut log=std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut dice=1u64; let mut roll=|n:usize| {dice^=dice<<13;dice^=dice>>7;dice^=dice<<17;(dice%n as u64) as usize};
    let names=["a","b","c","d","e","f"];
    for seed in 0..1000 {
        let n=2+roll(5); let mut s=Store::new();triggers(&s);
        let mut trees:Vec<_>=names[..n].iter().map(|name|listing(name,4)).collect();
        // Every series begins with identical lists shared by all worktrees.
        for t in &trees {puball(&mut s,t);}
        for step in 0..60 {
            let who=roll(n);let f=roll(4);let op=if step<12 {step} else {roll(12)};
            let t=&mut trees[who];t.at=10000+step as i64;t.revision+=1;
            let tx=s.db.transaction().unwrap();
            match op {
                0=>{}, // publish
                1=>{ let v=roll(8);let r=t.files.get_mut(&file(f)).unwrap();r.key=Some(format!("k{f}v{v}"));r.paths=format!(r#"["dep{v}","t{f}"]"#).into(); },
                2=>{t.files.get_mut(&file(f)).unwrap().key=Some(format!("rekey{step}"));},
                3=>{ // branch return
                    t.files.get_mut(&file(f)).unwrap().key=Some(format!("k{f}"));t.files.get_mut(&file(f)).unwrap().paths=format!(r#"["a","t{f}"]"#).into();
                },
                4=>{results::invalidate(&tx,&t.worktree,None).unwrap();},
                5=>{tx.execute("DELETE FROM test_file_keys WHERE worktree_id=?",[&t.worktree]).unwrap();},
                6=>{forget();}, // stopped/new daemon: mirror lost, keys stay
                7=>{forget();}, // restart
                8=>{tx.execute("INSERT OR REPLACE INTO meta VALUES('foreign',?)",[step.to_string()]).unwrap();},
                9=>{mirror::age();}, // full cleanup sweep eligibility
                10=>{let r=t.files.get_mut(&file(f)).unwrap();r.key=None;r.walk=None;},
                11=>{t.projects.get_mut("app").unwrap().hash=format!("env{step}");for (f,r) in &mut t.files {r.key=Some(format!("env{step}{}",f.path));}},
                _=>unreachable!()
            }
            tx.commit().unwrap();
            // Withdrawal/removal are observed BEFORE a survivor publishes. Stops keep keys.
            if !matches!(op,4|5|6) {puball(&mut s,t);}
            if op==9 {let tx=s.db.transaction().unwrap();t.sweep_all(&tx).unwrap();tx.commit().unwrap();}
            let raw=out(&s.db,"SELECT project,path,closure_paths,updated_by,updated_at FROM test_files ORDER BY 1,2");
            let keys=out(&s.db,"SELECT worktree_id,project,path,key,revision,pending FROM test_file_keys ORDER BY 1,2,3");
            let normalized=out(&s.db,"SELECT t.project,t.path,t.closure_paths,t.complete,t.method,w.key,w.walk_hash,w.list_updated_by=t.updated_by,w.list_updated_at=t.updated_at,w.recorded_at=t.updated_at FROM test_files t LEFT JOIN test_file_list_walks w USING(project,path) ORDER BY 1,2");
            let trusts=out(&s.db,"SELECT k.worktree_id,k.project,k.path,coalesce(k.key IS NOT NULL AND (t.updated_by=k.worktree_id OR p.key=k.key),0),coalesce(t.updated_by=k.worktree_id OR p.key=k.key,0) FROM test_file_keys k LEFT JOIN test_files t USING(project,path) LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=k.project AND p.path=k.path ORDER BY 1,2,3");
            let bound=out(&s.db,"SELECT w.project,w.path,w.key,w.walk_hash FROM test_file_list_walks w JOIN test_files t USING(project,path) WHERE w.list_updated_at=t.updated_at AND w.list_updated_by=t.updated_by ORDER BY 1,2");
            let counts=out(&s.db,"SELECT name,count(*) FROM counts GROUP BY name ORDER BY name");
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
