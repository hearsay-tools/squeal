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
        Cleaner::new(&f.service).age().unwrap();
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
            Cleaner::new(&f.service).age().unwrap();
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
    let (f,db)=fixture();
    // Deliberately disable incremental mode on an otherwise ordinary existing DB.
    db.execute_batch("PRAGMA auto_vacuum=NONE; VACUUM; CREATE TABLE review_bulk(x BLOB); INSERT INTO review_bulk VALUES(zeroblob(1048576)); DROP TABLE review_bulk;").unwrap();
    let free:i64=db.query_row("PRAGMA freelist_count",[],|r|r.get(0)).unwrap();
    assert!(free>0);
    Cleaner::new(&f.service).vacuum(Main).unwrap();
    assert_eq!(db.query_row("PRAGMA freelist_count",[],|r|r.get::<_,i64>(0)).unwrap(),free);
}
