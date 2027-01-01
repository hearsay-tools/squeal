// Use a Setup state, which belongs to this worktree and needs no file witness.
#[test]
#[ignore]
fn review706b_same_commit() {
    let show = |r: Read| {
        let roots = news::TempRoots::new(&[std::env::var("TMPDIR").unwrap()]);
        let plan = news::plan(&r.snapshot(&roots), None);
        let text = news::render(&plan, &"squeal".into(), 10000, &news::Context::default());
        text.map(|s| s.as_str().unwrap().to_string()).unwrap_or_default()
    };
    for (from,to) in [("fail","pass"),("pass","fail")] {
        for mode in ["separate", "rollback", "planted"] {
            let mut c = Case::new();
            let wt = c.book.worktree().to_owned();
            let tx = c.db.transaction().unwrap();
            let mut facts = consumers::Facts::new(1, Harness::OpenCode);
            facts.engine=Some(7);
            let kid = consumers::open(&tx,&consumers::Key::new(&wt,"a","kid").unwrap(),
                &squeal_hooks::Origin::Start {source:None}, &facts).unwrap().consumer;
            assert_eq!(tx.execute("UPDATE main.known_states SET outcome=?1,origin_kind='own',observed_at=0 WHERE worktree_id=?2 AND check_id=2", (from,&wt)).unwrap(),1);
            tx.execute("INSERT OR REPLACE INTO consumer_views VALUES (?1,'a','main',2,?2,NULL,1)",(&wt,from)).unwrap();
            tx.commit().unwrap();
            let old = snapshot(&c.scratch,&c.a);
            assert!(show(old).is_empty());
            let id=wt.clone();
            let result = move |tx:&rusqlite::Transaction<'_>| -> rusqlite::Result<()> {
                assert_eq!(tx.execute("UPDATE main.known_states SET outcome=?1 WHERE worktree_id=?2 AND check_id=2 AND outcome=?3",(to,&id,from))?,1);
                Ok(())
            };
            let stored=c.book.beside(deadline(), move |tx| {
                let patch=kid.patch(tx,consumers::Change::Reader(squeal_json::object!{"engine"=>7,"seen"=>1}))?;
                assert!(kid.touch(tx,2,false)? && consumers::apply(tx,&[patch])?);
                if mode!="separate" { result(tx)?; }
                if mode=="rollback" {return Err(rusqlite::Error::InvalidQuery)}
                Ok(())
            });
            assert_eq!(stored.is_err(),mode=="rollback");
            if mode=="separate" {
                let job=Job::journal(wt.clone(),Priority::Edit,move |tx,_| {
                    assert_eq!(tx.execute("UPDATE main.known_states SET outcome=?1 WHERE worktree_id=?2 AND check_id=2 AND outcome=?3",(to,&wt,from))?,1);
                    Ok(((),crate::writer::Effect::Files{dirty:vec![TestFileRef::new("p","x.js")],inventory:None}))
                });
                let ok=c.writers.writer(Main).submit(job).unwrap().wait_until(deadline());
                assert!(matches!(ok,Completion::Committed(())));
            }
            let warm=show(snapshot(&c.scratch,&c.a));
            let tx=c.db.transaction().unwrap();
            let cold=show(read(&tx,&c.a,1,None).unwrap());
            println!("CONTROL {mode}/{from} warm={warm:?} cold={cold:?}");
            assert_eq!(cold.is_empty(),mode=="rollback");
            if mode!="planted" { assert_eq!(warm,cold); }
        }
    }
}
