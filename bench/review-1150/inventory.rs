//! Independent 1150 probes, injected only on the review branch.
use super::*;
use super::mirror::{Store, file, listing};
use crate::inventory::{mirror as cache, parts};
use sha2::{Digest, Sha256};
use std::{process::Command, time::Instant};

const MISSING: &str = "SELECT count(*) FROM test_file_keys k WHERE k.key IS NOT NULL AND NOT EXISTS (SELECT 1 FROM test_file_imports i WHERE i.project=k.project AND i.path=k.path AND i.key=k.key)";
const MISSING_ENV: &str = "SELECT count(*) FROM worktree_environment_hashes h WHERE NOT EXISTS (SELECT 1 FROM environment_walks e WHERE e.project=h.project AND e.environment=h.hash)";
const ORPHANS: &str = "SELECT count(*) FROM test_file_imports i WHERE NOT EXISTS (SELECT 1 FROM test_file_keys k WHERE k.project=i.project AND k.path=i.path AND k.key=i.key)";

fn oracle(s: &Store, label: &str) {
    assert_eq!(s.count(MISSING), 0, "{label}: named import missing");
    assert_eq!(s.count(MISSING_ENV), 0, "{label}: named environment missing");
    let rows = s.count("SELECT count(*) FROM test_file_imports");
    let env = s.count("SELECT count(*) FROM environment_walks");
    eprintln!("RAW {label} imports={rows} environments={env}");
}

fn foreign(s: &Store, sql: &str) {
    // A genuinely separate process, committing SQLite as stable does.
    let out = Command::new("python3").args(["-c", "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.executescript(sys.argv[2]); c.commit()", s.db.path().unwrap(), sql]).output().unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[derive(Clone)]
struct Tree { content: Vec<Option<u64>>, env: u64, active: bool }
fn inventory(tree: &Tree, who: usize, at: i64) -> Inventory {
    let mut inv = listing(&format!("tree{who}"), 0);
    inv.at = at;
    inv.revision = at;
    inv.projects.get_mut("app").unwrap().hash = format!("env{}", tree.env);
    for (i,c) in tree.content.iter().enumerate() {
        if let Some(c) = c {
            let mut row = walks::view("unused", "", &format!("dep{c}")).files.remove(&walks::file()).unwrap();
            row.key = Some(format!("e{}f{i}c{c}", tree.env));
            row.paths = format!(r#"["dep{c}","t{i}"]"#).into();
            inv.files.insert(file(i), row);
        }
    }
    inv
}
fn publish(s: &mut Store, tree: &Tree, who: usize, at: i64) {
    s.publish(&inventory(tree, who, at));
}
fn rand(state: &mut u64, n: usize) -> usize {
    *state ^= *state << 13; *state ^= *state >> 7; *state ^= *state << 17;
    (*state % n as u64) as usize
}

#[test]
fn review_a_random_oracle() {
    let total = std::env::var("REVIEW_SERIES").ok().and_then(|s| s.parse().ok()).unwrap_or(1024);
    let selected=std::env::var("REVIEW_SEEDS").ok();
    let seeds:Vec<usize>=selected.map_or_else(||(1..=total).collect(),|s|s.split(',').map(|x|x.parse().unwrap()).collect());
    let pinned=std::env::var("REVIEW_PINNED_WRITER").is_ok();
    let dump=std::env::var("REVIEW_DUMP_ROWS").is_ok();
    for seed in seeds {
        let mut dice = seed as u64 * 7919;
        let n = 2 + rand(&mut dice, 9);
        let mut s = Store::new();
        let tree = Tree { content: vec![Some(0); 8], env: 0, active: true };
        let mut trees = vec![tree; n];
        let mut undo = trees.clone();
        for (i,t) in trees.iter().enumerate() { publish(&mut s,t,i,1); oracle(&s,&format!("A seed={seed} init={i}")); }
        for step in 0..48 {
            let who = rand(&mut dice, n);
            let f = rand(&mut dice, 12);
            let event = (step + rand(&mut dice, 16)) % 16;
            let at = 10 + step as i64;
            if !trees[who].active { trees[who].active = true; publish(&mut s,&trees[who],who,at); }
            match event {
                0 | 1 | 2 => {
                    undo[who] = trees[who].clone();
                    trees[who].content.resize(12, None);
                    trees[who].content[f] = Some((step + 1) as u64);
                },
                3 => std::mem::swap(&mut trees[who], &mut undo[who]),
                4 => { if f < trees[who].content.len() { trees[who].content[f] = None; } },
                5 => {
                    foreign(&s,&format!("DELETE FROM test_file_keys WHERE worktree_id='tree{who}'; DELETE FROM worktree_environment_hashes WHERE worktree_id='tree{who}';"));
                    trees[who].active = false;
                },
                6 => {
                    let mut dirty = trees[who].clone(); dirty.env += 999;
                    let inv = inventory(&dirty,who,at);
                    let tx = s.db.transaction().unwrap();
                    inv.prepare(&tx,0,parts::far()).unwrap();
                    inv.replace_tracked(&tx).unwrap();
                    inv.sweep_all(&tx).unwrap();
                    tx.rollback().unwrap(); cache::forget();
                },
                7 => cache::forget(),
                8 => foreign(&s,"INSERT OR REPLACE INTO test_file_keys SELECT 'stable',project,path,key,revision,pending FROM test_file_keys WHERE key IS NOT NULL ORDER BY worktree_id LIMIT 1; INSERT OR REPLACE INTO worktree_environment_hashes SELECT 'stable',project,hash,recorded_at FROM worktree_environment_hashes ORDER BY worktree_id LIMIT 1;"),
                9 => foreign(&s,if pinned {"DELETE FROM test_file_keys WHERE worktree_id IN ('stable','stable-old'); DELETE FROM worktree_environment_hashes WHERE worktree_id IN ('stable','stable-old');"} else {"DELETE FROM test_file_keys WHERE worktree_id='stable'; DELETE FROM worktree_environment_hashes WHERE worktree_id='stable';"}),
                10 => {
                    let inv = inventory(&trees[who],who,at);
                    cache::age();
                    let tx = s.db.transaction().unwrap(); inv.replace_tracked(&tx).unwrap();
                    let sweep = inv.sweep(&tx).unwrap(); tx.commit().unwrap();
                    if pinned {
                        let (path,key):(String,String)=s.db.query_row("SELECT path,key FROM test_file_keys WHERE key IS NOT NULL AND worktree_id LIKE 'tree%' ORDER BY worktree_id,project,path LIMIT 1",[],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
                        let old=format!("review-old-{seed}-{step}");
                        foreign(&s,&format!("INSERT OR REPLACE INTO test_file_imports SELECT project,path,'{old}',environment,imports,1 FROM test_file_imports WHERE project='app' AND path='{path}' AND key='{key}'; INSERT OR REPLACE INTO test_file_keys VALUES ('stable','app','{path}','{key}',1,NULL),('stable-old','app','{path}','{old}',1,NULL); INSERT OR REPLACE INTO worktree_environment_hashes SELECT 'stable',project,environment,1 FROM test_file_imports WHERE project='app' AND path='{path}' AND key='{key}'; INSERT OR REPLACE INTO worktree_environment_hashes SELECT 'stable-old',project,environment,1 FROM test_file_imports WHERE project='app' AND path='{path}' AND key='{key}';"));
                        if dump {eprintln!("CHOICE A seed={seed} step={step} live_path={path} live_key={key} constructed={old}");}
                    } else {
                        if dump {
                            let choice:(String,String,String)=s.db.query_row("SELECT path,key,environment FROM test_file_imports ORDER BY path,key LIMIT 1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
                            eprintln!("CHOICE A seed={seed} step={step} chosen={choice:?}");
                        }
                        foreign(&s,"INSERT OR REPLACE INTO test_file_keys SELECT 'stable',project,path,key,1,NULL FROM test_file_imports ORDER BY path,key LIMIT 1; INSERT OR REPLACE INTO worktree_environment_hashes SELECT 'stable',project,environment,1 FROM test_file_imports ORDER BY path,key LIMIT 1;");
                    }
                    if let Some(sweep) = sweep { let tx = s.db.transaction().unwrap(); assert!(sweep.until(&tx,parts::far()).unwrap().is_none()); tx.commit().unwrap(); }
                },
                11 => { let tx = s.db.transaction().unwrap(); crate::results::invalidate(&tx,&format!("tree{who}"),None).unwrap(); tx.commit().unwrap(); oracle(&s,"A withdrawn"); },
                12 => { let path = s.db.path().unwrap().to_string(); s.db = Connection::open(path).unwrap(); cache::forget(); },
                13 => { undo[who] = trees[who].clone(); trees[who].env = (trees[who].env+1)%4; },
                14 => { cache::forget(); std::mem::swap(&mut trees[who],&mut undo[who]); },
                _ => {
                    let inv = inventory(&trees[who],who,at);
                    let tx = s.db.transaction().unwrap(); inv.prepare(&tx,0,parts::far()).unwrap(); tx.commit().unwrap();
                    foreign(&s,"INSERT OR REPLACE INTO meta VALUES ('stable.writer','committed')");
                }
            }
            if trees[who].active { publish(&mut s,&trees[who],who,at); }
            oracle(&s,&format!("A seed={seed} step={step} event={event} trees={n}"));
            if dump && seed==513 && (36..=45).contains(&step) { dump_rows(&s,seed,&step.to_string()); }
        }
        // Make every file eligible for one final whole pass, including delisted files.
        cache::age(); s.publish(&listing("all",12)); oracle(&s,"A final whole");
        let orphan_env=s.count("SELECT count(*) FROM environment_walks e WHERE NOT EXISTS (SELECT 1 FROM worktree_environment_hashes h WHERE h.project=e.project AND h.hash=e.environment) AND NOT EXISTS (SELECT 1 FROM test_file_imports i WHERE i.project=e.project AND i.environment=e.environment)");
        eprintln!("CLEAN A seed={seed} orphan_imports={} orphan_environments={orphan_env}",s.count(ORPHANS));
        if dump {dump_rows(&s,seed,"final");}
        if pinned {assert_eq!(s.count(ORPHANS),0);assert_eq!(orphan_env,0);}
        let mut h = Sha256::new();
        for sql in ["SELECT project,path,key,environment,hex(imports) FROM test_file_imports ORDER BY 1,2,3", "SELECT project,environment,files,roots,hex(imports) FROM environment_walks ORDER BY 1,2"] {
            let mut q = s.db.prepare(sql).unwrap(); let cols = q.column_count();
            let rows = q.query_map([],|r| (0..cols).map(|i|r.get::<_,String>(i)).collect::<Result<Vec<_>>>()).unwrap();
            for row in rows { h.update(format!("{:?}",row.unwrap())); }
        }
        let digest:String = h.finalize().iter().map(|b|format!("{b:02x}")).collect();
        eprintln!("FINAL A seed={seed} sha={digest}");
    }
}

fn proc_field(path: &str, name: &str) -> u64 {
    std::fs::read_to_string(path).unwrap().lines().find_map(|l|l.strip_prefix(name)).unwrap().trim().parse().unwrap()
}
#[allow(unsafe_code)]
fn cpu_ns() -> u64 {
    let mut t = libc::timespec { tv_sec:0, tv_nsec:0 };
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID,&mut t) },0);
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}
#[allow(unsafe_code)]
fn page_misses(db: &Connection) -> i32 {
    let (mut current,mut high) = (0,0);
    assert_eq!(unsafe { rusqlite::ffi::sqlite3_db_status(db.handle(),rusqlite::ffi::SQLITE_DBSTATUS_CACHE_MISS,&mut current,&mut high,0) },0);
    current
}

#[test]
fn review_c_size_cost() {
    for pair in 0..3 {
        let mut s = Store::new();
        s.db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA cache_size=-2048").unwrap();
        let mut a = listing("tree0",2048);
        for i in 0..10 {
            let mut inv = listing(&format!("tree{i}"),2048);
            // Distinct historical keys for each peer at each path.
            for row in inv.files.values_mut() { row.key = Some(format!("{}-peer{i}",row.key.as_ref().unwrap())); }
            s.publish(&inv);
            if i==0 { a=inv; }
        }
        let mut max_ms = 0f64;
        let start_cpu=cpu_ns(); let start_misses=page_misses(&s.db);
        let start_read=proc_field("/proc/self/io","read_bytes:");
        for edit in 0..200 {
            // Match an edit's withdrawal and republication, including occasional lost mirrors.
            if edit%10==9 { cache::forget(); }
            let begin=Instant::now(); let tx=s.db.transaction().unwrap();
            crate::results::invalidate(&tx,"tree0",None).unwrap(); tx.commit().unwrap();
            max_ms=max_ms.max(begin.elapsed().as_secs_f64()*1000.);
            a.files.get_mut(&file(7)).unwrap().key=Some(format!("edit{edit}")); a.at+=1;
            let begin=Instant::now(); let tx=s.db.transaction().unwrap();
            a.prepare(&tx,0,parts::far()).unwrap(); tx.commit().unwrap();
            max_ms=max_ms.max(begin.elapsed().as_secs_f64()*1000.);
            let begin=Instant::now(); let tx=s.db.transaction().unwrap();
            a.replace_tracked(&tx).unwrap(); let sweep=a.sweep(&tx).unwrap(); tx.commit().unwrap();
            max_ms=max_ms.max(begin.elapsed().as_secs_f64()*1000.);
            if let Some(mut sweep)=sweep { loop { let begin=Instant::now(); let tx=s.db.transaction().unwrap(); let next=sweep.part(&tx,Instant::now()+parts::PART).unwrap(); tx.commit().unwrap(); max_ms=max_ms.max(begin.elapsed().as_secs_f64()*1000.); if let Some(next)=next {sweep=next;}else{break;} } }
            eprintln!("RAW C pair={pair} edit={edit} rows={} max_tx_ms={max_ms:.3}",s.count("SELECT count(*) FROM test_file_imports"));
        }
        let cpu=cpu_ns()-start_cpu; let misses=page_misses(&s.db)-start_misses;
        let physical=proc_field("/proc/self/io","read_bytes:")-start_read;
        eprintln!("FINAL C pair={pair} rows={} envs={} cpu_ns_per_edit={} cache_read_bytes={} physical_read_bytes={} longest_tx_ms={max_ms:.3}",s.count("SELECT count(*) FROM test_file_imports"),s.count("SELECT count(*) FROM environment_walks"),cpu/200,u64::try_from(misses).unwrap()*4096,physical);
        oracle(&s,"C final");
    }
}

#[test]
fn review_c_day_restarts() {
    let mut s=Store::new(); let mut inv=listing("tree0",32); s.publish(&inv);
    let mut high=0;
    for restart in 0..288 {
        // A process restart destroys both mirror and clock, unlike a connection reopen.
        cache::swap(Default::default());
        for edit in 0..4 {
            inv.at+=1; inv.projects.get_mut("app").unwrap().hash=format!("e{restart}-{edit}");
            for (i,row) in inv.files.values_mut().enumerate() { row.key=Some(format!("r{restart}e{edit}f{i}")); }
            s.publish(&inv); oracle(&s,&format!("C day restart={restart} edit={edit}"));
        }
        high=high.max(s.count("SELECT count(*) FROM test_file_imports"));
    }
    eprintln!("FINAL DAY simulated_minutes=1440 restarts=288 high_imports={high} imports={} environments={}",s.count("SELECT count(*) FROM test_file_imports"),s.count("SELECT count(*) FROM environment_walks"));
    assert!(high<=64);
    assert!(s.count("SELECT count(*) FROM environment_walks")<=4);
}

#[test]
fn review_guards() {
    // Adversarial ordering for a point lookup and a whole sweep.
    for whole in [false,true] {
        let mut s=Store::new(); let mut a=listing("tree0",4); s.publish(&a);
        a.files.get_mut(&file(1)).unwrap().key=Some("new".into());
        if whole {cache::age();}
        let tx=s.db.transaction().unwrap(); a.replace_tracked(&tx).unwrap(); let sweep=a.sweep(&tx).unwrap().unwrap(); tx.commit().unwrap();
        foreign(&s,"INSERT INTO test_file_keys VALUES ('stable','app','t1','k1',1,NULL); INSERT INTO worktree_environment_hashes VALUES ('stable','app','env',1);");
        let tx=s.db.transaction().unwrap(); sweep.until(&tx,parts::far()).unwrap(); tx.commit().unwrap(); oracle(&s,"D stable names queued old key");
    }
    // A peer prunes a previously shared walk; a stale mirror must not skip restoring it.
    for nonce_only in [false,true] {
        let mut s=Store::new(); let a=listing("tree0",4); s.publish(&a);
        let sql="DELETE FROM test_file_imports WHERE path='t1'; UPDATE test_files SET updated_by='stable' WHERE path='t1';";
        if nonce_only {s.db.execute_batch(sql).unwrap();} else {foreign(&s,"DELETE FROM test_file_imports WHERE path='t1';");}
        s.publish(&a); oracle(&s,"D invalidated mirror");
    }
    let mut s=Store::new(); let a=listing("tree0",4); s.publish(&a);
    foreign(&s,"INSERT INTO test_file_imports SELECT project,path,'orphan',environment,imports,1 FROM test_file_imports WHERE path='t1';");
    cache::age(); s.publish(&a); assert_eq!(s.count(ORPHANS),0,"whole pass must eventually run");
}

fn dump_rows(s:&Store,seed:usize,at:&str) {
    for (table,sql) in [
      ("imports","SELECT i.project,i.path,i.key,i.environment,hex(i.imports),coalesce((SELECT group_concat(worktree_id,',') FROM (SELECT worktree_id FROM test_file_keys k WHERE k.project=i.project AND k.path=i.path AND k.key=i.key ORDER BY worktree_id)),'') FROM test_file_imports i ORDER BY 1,2,3"),
      ("environments","SELECT e.project,e.environment,e.files,e.roots,hex(e.imports),coalesce((SELECT group_concat(worktree_id,',') FROM (SELECT worktree_id FROM worktree_environment_hashes h WHERE h.project=e.project AND h.hash=e.environment ORDER BY worktree_id)),'') FROM environment_walks e ORDER BY 1,2")
    ] {
      let mut q=s.db.prepare(sql).unwrap();let cols=q.column_count();
      let rows=q.query_map([],|r|(0..cols).map(|i|r.get::<_,String>(i)).collect::<Result<Vec<_>>>()).unwrap();
      for row in rows {eprintln!("ROW A seed={seed} at={at} table={table} data={}",squeal_json::to_string(&squeal_json::Value::from(row.unwrap())));}
    }
}
