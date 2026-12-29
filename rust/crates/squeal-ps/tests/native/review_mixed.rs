use super::*;

#[test]
fn review_mixed_sql_oracle() {
    let clone = Clone::new("review-mixed");
    for (tree, held) in [("app",false),("held",true)] {
        clone.serve(tree,0,0);
        fs::write(clone.base().join(tree).join("squeal.config.json"),
            r#"{"vitest":[{"name":"p"}],"checks":[{"name":"browser","runner":"vitest","at":"manual","tests":["manual-*"]}]}"#).unwrap();
        let db=Connection::open(clone.store()).unwrap();
        let root=clone.base().join(tree);
        let id=squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        for (path,pending,key) in [
            ("auto-running","running",Some("key")),
            ("manual-running","running",Some("key")),
            ("auto-key","queued",Some("key")),
            ("auto-no-key","queued",None),
            ("manual-key","queued",Some("key")),
            ("manual-no-key","queued",None),
            ("manual-asked","queued",Some("key")),
            ("idle", "",Some("key")),
        ] {
            db.execute("INSERT INTO test_file_keys(worktree_id,project,path,key,revision,pending) VALUES(?,'p',?,?,1,?)",
                rusqlite::params![id,path,key,if pending.is_empty(){None}else{Some(pending)}]).unwrap();
        }
        db.execute("INSERT INTO checkpoints(id,worktree_id,revision,kind,test_files,started_at) VALUES(?,?,1,'run-all','[{\"project\":\"p\",\"path\":\"manual-asked\"}]',1)", [&id,&id]).unwrap();
        if held {
            db.execute("INSERT INTO meta(key,value) VALUES(?,?)",[format!("command-hold:{id}"),r#"{"v":1,"entries":[{"token":"held","since":1,"until":9000000000000,"command":"test","wrapper":null,"child":null}]}"#.into()]).unwrap();
        }
        let mut stmt=db.prepare("SELECT path,pending,key FROM test_file_keys WHERE worktree_id=? ORDER BY path").unwrap();
        for r in stmt.query_map([&id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,Option<String>>(2)?))).unwrap() {
            println!("PS-RAW,{tree},{held},{:?}",r.unwrap());
        }
    }
    let db=Connection::open(clone.store()).unwrap();
    let oracle:(i64,i64,i64)=db.query_row("SELECT sum(pending='running'),sum(pending='queued' AND (path NOT LIKE 'manual-%' OR path='manual-asked')),sum(pending='queued' AND path LIKE 'manual-%' AND path<>'manual-asked') FROM test_file_keys", [], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
    let start=std::time::Instant::now();
    let text=clone.text(&["--full"]);
    let row=clone.json();
    println!("PS-TEXT\n{text}\nPS-JSON\n{row}\nPS-SQL,{oracle:?},elapsed_ms={}",start.elapsed().as_millis());
    assert_eq!(oracle,(4,6,4));
    assert_eq!(cells(&text),pair("2 worktrees","4 running, 6 pending, 4 on request (squeal run browser)"));
    assert_eq!(row["work"]["running"],oracle.0);
    assert_eq!(row["work"]["pending"],oracle.1);
    assert_eq!(row["work"]["onRequest"],oracle.2);
    for tree in row["worktrees"].as_array().unwrap() {
        assert_eq!(tree["running"],2); assert_eq!(tree["pending"],3); assert_eq!(tree["onRequest"],2);
    }
}

#[test]
fn review_ps_scale() {
    let clone=Clone::new("review-scale");
    let db=Connection::open(clone.store()).unwrap();
    for i in 0..32 {
        let tree=if i==0 {"app".to_string()}else{format!("trees/{i}")};
        clone.serve(&tree,0,0);
        fs::write(clone.base().join(&tree).join("squeal.config.json"),r#"{"vitest":[{"name":"p"}],"checks":[{"name":"browser","runner":"vitest","at":"manual","tests":["manual-*"]}]}"#).unwrap();
        let root=clone.base().join(tree);
        let id=squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        db.execute_batch("BEGIN").unwrap();
        for n in 0..if i==0 {1562+16}else{1562} {
            let path=format!("{}-{n}",if n%2==0{"manual"}else{"auto"});
            db.execute("INSERT INTO test_file_keys(worktree_id,project,path,key,revision,pending) VALUES(?,'p',?,'k',1,'queued')",[&id,&path]).unwrap();
        }
        db.execute_batch("COMMIT").unwrap();
    }
    let now=std::time::Instant::now();
    let text=clone.text(&["--full"]);
    let text_ms=now.elapsed().as_millis();
    let now=std::time::Instant::now();
    let row=clone.json();
    let json_ms=now.elapsed().as_millis();
    println!("PS-SCALE,32,50000,text_ms={text_ms},json_ms={json_ms},work={}",row["work"]);
    assert_eq!(row["work"]["pending"],25000);assert_eq!(row["work"]["onRequest"],25000);
    assert!(text.contains("25000 pending, 25000 on request"));
}

#[test]
fn review_manual_retry_is_pending() {
    let clone=Clone::new("review-manual-retry");
    clone.serve("app",1,0);
    fs::write(clone.base().join("app/squeal.config.json"),r#"{"vitest":[{"name":"p"}],"checks":[{"name":"browser","runner":"vitest","at":"manual"}]}"#).unwrap();
    let db=Connection::open(clone.store()).unwrap();
    let root=clone.base().join("app");
    let id=squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
    let retry=squeal_json::array![squeal_json::object!{
        "testFile"=>squeal_json::object!{"project"=>"p","path"=>"queued-0.test.ts"},
        "key"=>"k","askedIn"=>id.clone(),"askedAt"=>1,"reason"=>"environment","noResult"=>true,
        "claim"=>squeal_json::object!{"worktreeId"=>id.clone(),"at"=>2}
    }];
    db.execute("INSERT INTO meta(key,value) VALUES('retries',?)",[squeal_json::to_string(&retry)]).unwrap();
    let text=clone.text(&[]);
    let row=clone.json();
    let pending:i64=db.query_row("SELECT count(*) FROM test_file_keys WHERE pending='queued'",[],|r|r.get(0)).unwrap();
    println!("MANUAL-RETRY,sql_queued={pending},work={},text={:?}",row["work"],cells(&text));
    assert_eq!(row["work"]["pending"],1);
    assert_eq!(cells(&text),pair("app","1 pending"));
}
