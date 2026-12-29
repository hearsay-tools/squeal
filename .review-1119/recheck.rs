
#[test]
fn review_1119_rechecks_peer_uses_for_every_retention_reason() {
    let f = Fixture::new();
    let cutoff = 1000;
    let mut db = open(&f, Main);
    db.execute_batch("INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES
      ('main','/fixture/main','/fixture',1,1),('peer','/fixture/peer','/fixture',0,1);
      INSERT INTO test_file_keys(worktree_id,project,path,key,revision) VALUES ('later','p','x','register',1);
      INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES
      (1,'live','pass',1,'peer',1,0,'r',1,1),
      (2,'recent','pass',1,'peer',1,0,'r',1,1),
      (3,'register','pass',1,'peer',1,0,'r',1,1),
      (4,'promote-main','pass',1,'later-main',1,0,'r',1,1),
      (5,'delete-successor','pass',1,'main',1,0,'r',1,1),
      (5,'successor','pass',1,'main',1,0,'r',2,1),
      (6,'live','fail',1,'removed',1,0,'r',1,1),
      (7,'gone','skip',1,'removed',1,0,'r',1,1);").unwrap();
    let tx=db.transaction().unwrap();
    let [_, due]=RESULTS.page(&tx,None,cutoff,PAGE).unwrap();
    assert_eq!(due.len(),6);
    tx.commit().unwrap();
    open(&f,Main).execute_batch("BEGIN IMMEDIATE;
      INSERT INTO test_file_keys(worktree_id,project,path,key,revision) VALUES ('peer','p','x','live',1);
      INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
      VALUES (8,'recent','pass',1,'peer',1,0,'r',1000,1);
      INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES
      ('later','/fixture/later','/fixture',0,1),('later-main','/fixture/later-main','/fixture',1,1);
      DELETE FROM results WHERE key='successor'; COMMIT;").unwrap();
    let tx=db.transaction().unwrap();
    assert_eq!(RESULTS.take(&tx,&due,cutoff,ROWS).unwrap(),6);
    tx.commit().unwrap();
    let mut ask=db.prepare("SELECT key,count(*) FROM results GROUP BY key ORDER BY key").unwrap();
    let rows: Vec<(String,i64)>=ask.query_map([],|r|Ok((r.get(0)?,r.get(1)?))).unwrap().map(Result::unwrap).collect();
    println!("RECHECK RAW {rows:?}");
    assert_eq!(rows, vec![("delete-successor".into(),1),("live".into(),2),("promote-main".into(),1),("recent".into(),2),("register".into(),1)]);
}
