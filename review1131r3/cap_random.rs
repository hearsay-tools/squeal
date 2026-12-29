// Reviewer-only append to tests/service/cleaner/aging/cap.rs.
fn review1133_used(db: &Connection) -> i64 {
    db.query_row("SELECT (page_count-freelist_count)*page_size FROM pragma_page_count,pragma_freelist_count,pragma_page_size", [], |r| r.get(0)).unwrap()
}
fn review1133_rng(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed as usize
}

#[test]
fn review1133_two_hundred_random_cap_series() {
    let mut random = 1133u64;
    let mut reached = 0;
    let mut impossible = 0;
    for sequence in 0..200usize {
        let (f, mut db) = fixture();
        db.execute_batch("DELETE FROM results; DELETE FROM test_file_keys; DELETE FROM failure_texts;
            DELETE FROM known_states; DELETE FROM runs; DELETE FROM checks;
            DELETE FROM meta WHERE key IN ('replaced-failures','unknown-runs');").unwrap();
        let trees = 1 + review1133_rng(&mut random) % 4;
        let mode = sequence % 4;
        let now = hooks::now().ok().unwrap();
        let old = now - 9 * DAY;
        let mut roots = vec![f.settings.root.clone()];
        for tree in 1..trees {
            let root = f.settings.root.parent().unwrap().join(format!("review-tree-{tree}"));
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join(".git"), "gitdir: x").unwrap();
            db.execute("INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,'/c',0,1)",
                (format!("tree{tree}"), root.to_str().unwrap())).unwrap();
            roots.push(root);
        }
        let mut protected = vec![];
        let tx = db.transaction().unwrap();
        let add = "INSERT INTO results(check_id,key,outcome,duration_ms,failure_id,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
                   VALUES (?1,?2,?3,1,?4,?5,1,0,?6,?7,?8)";
        for tree in 0..trees {
            let wt = if tree == 0 { "m".to_owned() } else { format!("tree{tree}") };
            for slot in 0..3 {
                let key = format!("live-{tree}-{slot}");
                let id = (tree * 3 + slot + 1) as i64;
                let path = format!("{tree}-{slot}.js");
                let outcome = if slot == 1 { "fail" } else { "pass" };
                let pending = match slot { 1 => Some("queued"), 2 => Some("running"), _ => None };
                tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (?,'file','p',?,'',0,?)", (id, &path, old)).unwrap();
                tx.execute(add, rusqlite::params![id,key,outcome,Option::<String>::None,wt,"owned",old,old]).unwrap();
                tx.execute("INSERT INTO test_file_keys VALUES (?,'p',?,?,1,?)", rusqlite::params![wt,path,key,pending]).unwrap();
                tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES (?,?,?,'current')", rusqlite::params![wt,id,outcome]).unwrap();
                protected.push(key);
            }
        }
        let cold = 20 + review1133_rng(&mut random) % 25;
        for item in 0..cold {
            let key = format!("cold-{item}");
            let failure = format!("failure-{item}");
            tx.execute(add, rusqlite::params![1000 + item as i64,key,"fail",failure,"gone","cold-run",now,item as i64]).unwrap();
            // Overflow pages make used-byte shrink observable without assuming B-tree packing.
            tx.execute("INSERT INTO failure_texts(id,summary,errors) VALUES (?,hex(zeroblob(8192)),'[]')", [&failure]).unwrap();
        }
        tx.execute("INSERT INTO runs(id,worktree_id,revision,test_files,log_dir,started_at,ended_at,end_state) VALUES ('owned','m',1,'[]','',?1,?1,'completed'),('red-run','m',1,'[]','',?1,?1,'completed'),('owed-run','m',1,'[]','',?1,NULL,NULL),('unknown-run','m',1,'[]','',?1,?1,'completed'),('latest','m',1,'[]','',?2,?2,'completed')", (old,now)).unwrap();
        tx.execute("INSERT INTO failure_texts(id,summary,errors) VALUES ('red-text','red','[]')", []).unwrap();
        tx.execute("INSERT OR REPLACE INTO meta VALUES ('replaced-failures',?)", [format!(r#"[{{"failureId":"red-text","provenance":{{"runId":"red-run","recordedAt":{now}}}}}]"#)]).unwrap();
        tx.execute("INSERT OR REPLACE INTO meta VALUES ('unknown-runs',?)", [r#"[{"worktreeId":"m","runId":"unknown-run"}]"#]).unwrap();
        tx.commit().unwrap();
        let before = review1133_used(&db);
        db.execute_batch("SAVEPOINT cold; DELETE FROM results WHERE key GLOB 'cold-*'; DELETE FROM failure_texts WHERE id GLOB 'failure-*';").unwrap();
        let minimum = review1133_used(&db);
        db.execute_batch("ROLLBACK TO cold; RELEASE cold").unwrap();
        assert!(minimum + 65536 < before, "fixture did not create disposable used pages");
        let cap = match mode { 1 => (before + minimum) / 2, 2 => 1, _ => 0 };
        for root in &roots {
            let config = match mode {
                0 => r#"{"store":{"retentionDays":7}}"#.to_owned(),
                1 | 2 => format!(r#"{{"store":{{"retentionDays":7,"maxSizeMb":{}}}}}"#, cap as f64 / 1048576.),
                _ => r#"{"store":{"retentionDays":7,"maxSizeMb":-1}}"#.to_owned(),
            };
            fs::write(root.join("squeal.config.json"), config).unwrap();
        }
        if mode == 3 {
            let loaded = squeal_policy::load_bounded_policy(&roots[0]).unwrap();
            assert!(!loaded.problems.is_empty(), "invalid cap must be diagnosed");
            assert_eq!(size::limits(&Cleaner::new(&f.service)).unwrap().unwrap().1, None);
        }
        let start = Instant::now();
        let mut cleaner = Cleaner::new(&f.service);
        cleaner.age().unwrap();
        let elapsed = start.elapsed().as_millis();
        for key in &protected {
            assert_eq!(db.query_row("SELECT count(*) FROM results WHERE key=?", [key], |r| r.get::<_,i64>(0)).unwrap(),1,"sequence {sequence} lost current/needed key {key}");
        }
        for id in ["owned","red-run","owed-run","unknown-run"] {
            assert_eq!(db.query_row("SELECT count(*) FROM runs WHERE id=?", [id], |r| r.get::<_,i64>(0)).unwrap(),1,"sequence {sequence} lost run {id}");
        }
        assert_eq!(db.query_row("SELECT count(*) FROM failure_texts WHERE id='red-text'", [], |r| r.get::<_,i64>(0)).unwrap(),1);
        let count = db.query_row("SELECT count(*) FROM results", [], |r| r.get::<_,i64>(0)).unwrap();
        let after = review1133_used(&db);
        match mode {
            0 | 3 => assert_eq!(count, (protected.len() + cold) as i64, "default/invalid cap removed by size"),
            1 => { assert!(after <= cap, "reachable cap not reached: {after}>{cap}"); reached += 1; },
            _ => { assert_eq!(count, protected.len() as i64); assert!(after > cap); impossible += 1; }
        }
        // A second impossible-cap pass must finish, preserve keys and not recreate disposable rows.
        if mode == 2 {
            cleaner.age().unwrap();
            assert_eq!(db.query_row("SELECT count(*) FROM results", [], |r| r.get::<_,i64>(0)).unwrap(),count);
        }
        println!("{{\"review1133\":\"series\",\"sequence\":{sequence},\"trees\":{trees},\"mode\":{mode},\"protected\":{},\"cold\":{cold},\"before\":{before},\"after\":{after},\"cap\":{cap},\"ms\":{elapsed}}}",protected.len());
    }
    assert_eq!((reached,impossible),(50,50));
}

#[test]
fn review1133_newer_row_and_named_text_guards() {
    let (_f, mut db) = fixture();
    db.execute("INSERT INTO failure_texts VALUES ('named','text','[]')", []).unwrap();
    db.execute("UPDATE results SET failure_id='named' WHERE key='cold'", []).unwrap();
    let tx=db.transaction().unwrap();
    let (_, selected)=size::page(&tx,UNPROTECTED,(i64::MIN,i64::MIN),512).unwrap();
    tx.commit().unwrap();
    // A replacement row at the same key invalidates the selected row identity.
    db.execute("DELETE FROM results WHERE key='warm'",[]).unwrap();
    db.execute("INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (2,'warm','pass',1,'other',1,0,'r',1,2)",[]).unwrap();
    // One warmer row holds the entire set, even when an older row is still selected.
    db.execute("INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (2,'cold','pass',1,'other',1,0,'r',1,100)",[]).unwrap();
    let tx=db.transaction().unwrap();
    size::take(&tx,UNPROTECTED,&selected,1,&HashSet::from(["named".to_owned()])).unwrap();
    tx.commit().unwrap();
    assert_eq!(keys(&db),"cold,cold,live,main,warm");
    // Now make cold eligible. Removing its rows must not remove a named failure text.
    db.execute("UPDATE results SET last_used_at=1 WHERE key='cold'",[]).unwrap();
    let tx=db.transaction().unwrap();
    let (_, selected)=size::page(&tx,UNPROTECTED,(i64::MIN,i64::MIN),512).unwrap();
    size::take(&tx,UNPROTECTED,&selected,1,&HashSet::from(["named".to_owned()])).unwrap();
    tx.commit().unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM failure_texts WHERE id='named'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
}

#[test]
fn review1133_shared_text_stays_for_another_key() {
    let (_f,mut db)=fixture();
    db.execute("INSERT INTO failure_texts VALUES ('shared','text','[]')",[]).unwrap();
    db.execute("UPDATE results SET failure_id='shared' WHERE key IN ('cold','live')",[]).unwrap();
    let tx=db.transaction().unwrap();
    let (_,selected)=size::page(&tx,UNPROTECTED,(i64::MIN,i64::MIN),512).unwrap();
    size::take(&tx,UNPROTECTED,&selected,1,&HashSet::new()).unwrap();
    tx.commit().unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM failure_texts WHERE id='shared'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
}

#[test]
fn review1133_nonincremental_vacuum_terminates() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("PRAGMA auto_vacuum=NONE; CREATE TABLE x(x BLOB); INSERT INTO x VALUES(zeroblob(1048576)); DROP TABLE x;").unwrap();
    let free: i64 = db.query_row("PRAGMA freelist_count", [], |r| r.get(0)).unwrap();
    assert!(free > 0);
    let start = Instant::now();
    let tx = db.transaction().unwrap();
    assert_eq!(size::vacuum_step(&tx).unwrap(), free);
    // One step without progress ends it, long before HOLD.
    assert!(start.elapsed() < Duration::from_millis(40), "{:?}", start.elapsed());
}

fn r3_out() -> Option<std::path::PathBuf> {
    std::env::var_os("REVIEW_OUT").map(Into::into)
}
fn r3_copy(db: &Connection, f: &Fixture, to: &std::path::Path) {
    let busy: i64 = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).unwrap();
    assert_eq!(busy, 0, "copy must not miss the WAL");
    fs::create_dir_all(to).unwrap();
    fs::copy(f.service.scratch.database(Main).unwrap(), to.join("store.sqlite")).unwrap();
}

/// Files with 1 to 5 versions of a key, results by several worktrees, whole
/// sets of 1 to 60 rows (one in 25: 300), ties in the last use, shared texts.
#[test]
fn review3_stores_for_stable() {
    let Some(out) = r3_out() else { return };
    let mut seed = 0x1131_u64;
    for n in 0..240usize {
        let (f, mut db) = fixture();
        db.execute_batch("DELETE FROM results; DELETE FROM test_file_keys; DELETE FROM failure_texts;
            DELETE FROM known_states; DELETE FROM runs; DELETE FROM checks;").unwrap();
        let mut rng = |m: usize| review1133_rng(&mut seed) % m;
        let now = hooks::now().ok().unwrap();
        let trees = 1 + rng(4);
        let mut roots = vec![f.settings.root.clone()];
        let mut ids = vec!["m".to_owned()];
        for t in 1..trees {
            let root = f.settings.root.parent().unwrap().join(format!("r3-{t}"));
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join(".git"), "gitdir: x").unwrap();
            db.execute("INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,'/c',0,1)",
                (format!("t{t}"), root.to_str().unwrap())).unwrap();
            roots.push(root);
            ids.push(format!("t{t}"));
        }
        ids.push("gone".into());
        let tx = db.transaction().unwrap();
        let files = 8 + rng(30);
        for file in 0..files {
            let versions = 1 + rng(5);
            for v in 0..versions {
                let rows = if rng(25) == 0 { 300 } else { 1 + rng(60) };
                let key = format!("k{file:02}-{v}");
                let by = ids[rng(ids.len())].clone();
                let at = now - rng(12 * 24) as i64 * 3_600_000 - 1000;
                let used = if rng(3) == 0 { now - DAY } else { (at + rng(48) as i64 * 3_600_000).min(now) };
                let run = format!("run-{file}-{v}");
                tx.execute("INSERT INTO runs(id,worktree_id,revision,test_files,log_dir,started_at,ended_at,end_state) VALUES (?1,?2,1,'[]','',?3,?3,'completed')", rusqlite::params![run, by, at]).unwrap();
                for row in 0..rows {
                    let text = (rng(6) == 0).then(|| format!("x{}", rng(400)));
                    if let Some(t) = &text {
                        tx.execute("INSERT OR IGNORE INTO failure_texts VALUES (?,hex(zeroblob(?)),'[]')", rusqlite::params![t, rng(3000) as i64]).unwrap();
                    }
                    let check = (file * 400 + row + 1) as i64;
                    tx.execute("INSERT OR IGNORE INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (?,?,'p',?,?,0,?)",
                        rusqlite::params![check, if row == 0 { "file" } else { "test" }, format!("{file}.js"), if row == 0 { String::new() } else { format!("t{row}") }, at]).unwrap();
                    tx.execute("INSERT INTO results(check_id,key,outcome,duration_ms,failure_id,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (?,?,?,1,?,?,1,0,?,?,?)",
                        rusqlite::params![check, key, if text.is_some() { "fail" } else { "pass" }, text, by, run, at, used]).unwrap();
                }
            }
            for id in &ids[..trees] {
                let key = (rng(5) > 0).then(|| format!("k{file:02}-{}", rng(versions)));
                let pending = if rng(4) == 0 { Some("queued") } else { None };
                tx.execute("INSERT INTO test_file_keys VALUES (?,'p',?,?,1,?)", rusqlite::params![id, format!("{file}.js"), key, pending]).unwrap();
            }
        }
        tx.commit().unwrap();
        let dir = out.join(format!("{n:03}"));
        r3_copy(&db, &f, &dir.join("pre/squeal"));
        let before = review1133_used(&db);
        // None, far above, a part of it, not reachable.
        let cap = match n % 6 { 0 => None, 1 => Some(before * 2), 5 => Some(1), _ => Some(before * (15 + rng(80) as i64) / 100) };
        let store = cap.map_or(r#"{"store":{"retentionDays":7}}"#.to_owned(),
            |c| format!(r#"{{"store":{{"retentionDays":7,"maxSizeMb":{}}}}}"#, c as f64 / 1048576.));
        for root in &roots { fs::write(root.join("squeal.config.json"), &store).unwrap(); }
        let start = Instant::now();
        let mut cleaner = Cleaner::new(&f.service);
        cleaner.age().unwrap();
        let ms = start.elapsed().as_millis();
        r3_copy(&db, &f, &dir.join("rust/squeal"));
        let first = review1133_used(&db);
        cleaner.age().unwrap();
        r3_copy(&db, &f, &dir.join("again/squeal"));
        fs::write(dir.join("case.json"), format!(r#"{{"n":{n},"trees":{trees},"now":{now},"cap":{},"before":{before},"after":{first},"ms":{ms}}}"#,
            cap.map_or("null".into(), |c| c.to_string()))).unwrap();
    }
}

/// 60,000 rows of 6,000 sets and one of 3,000 rows. An outside process asks
/// for the write lock all the time.
#[test]
fn review3_lock_beside_a_peer() {
    let Some(out) = r3_out() else { return };
    let (f, db) = fixture();
    let now = hooks::now().ok().unwrap();
    db.execute("INSERT INTO failure_texts SELECT 'x'||value,hex(zeroblob(4000)),'[]' FROM (WITH RECURSIVE n(value) AS (SELECT 1 UNION ALL SELECT value+1 FROM n WHERE value<6000) SELECT value FROM n)", []).unwrap();
    db.execute("INSERT INTO results(check_id,key,outcome,duration_ms,failure_id,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
        SELECT 100+i,'k'||((i*7919)%6000),'fail',1,'x'||(1+i%6000),'other',1,0,'r',?1,?1-((i*7919)%6000) FROM
        (WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<60000) SELECT i FROM n)", [now]).unwrap();
    db.execute("INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
        SELECT 100000+i,'huge','pass',1,'other',1,0,'r',?1,5 FROM
        (WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<3000) SELECT i FROM n)", [now]).unwrap();
    let dir = out.join("lock");
    r3_copy(&db, &f, &dir.join("pre/squeal"));
    let before = review1133_used(&db);
    let cap = before / 4;
    fs::write(f.settings.root.join("squeal.config.json"), format!(r#"{{"store":{{"maxSizeMb":{}}}}}"#, cap as f64 / 1048576.)).unwrap();
    fs::write(dir.join("case.json"), format!(r#"{{"now":{now},"cap":{cap},"before":{before}}}"#)).unwrap();
    let stop = dir.join("stop");
    let mut peer = std::process::Command::new("python3")
        .arg(std::env::var("REVIEW_PEER").unwrap())
        .arg(f.service.scratch.database(Main).unwrap()).arg(&stop).arg("rust").spawn().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let start = Instant::now();
    let done = Cleaner::new(&f.service).age();
    let ms = start.elapsed().as_millis();
    fs::write(&stop, "").unwrap();
    peer.wait().unwrap();
    done.unwrap();
    println!("RAW lock side=rust age_ms={ms} before={before} cap={cap} after={} rows={}", review1133_used(&db),
        db.query_row("SELECT count(*) FROM results", [], |r| r.get::<_, i64>(0)).unwrap());
    assert!(review1133_used(&db) <= cap);
}
