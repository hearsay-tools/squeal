
#[test]
fn review_1235_retire_and_overtake() {
    let bed=Bed::new();
    let root=bed._tmp.path().join("reborn").to_str().unwrap().to_owned();
    let id=squeal_keys::files::worktree_id(&root);
    let again=|at:i64| {
        let root=root.clone();
        bed.submit(&id,move |tx| {
            crate::ledger::register(tx,&root,"/git",false,at)?;
            Ok(Effect::Worktree)
        });
    };
    let part=|rev:i64, key:&'static str,inventory:Option<i64>| {
        let name=id.clone();
        bed.submit(&id,move |tx| {
            tx.execute("INSERT OR REPLACE INTO test_file_keys VALUES (?,'p','a.js',?,?,NULL)",rusqlite::params![name,key,rev])?;
            Ok(Effect::Files{dirty:vec![TestFileRef::new("p","a.js")],inventory})
        });
    };
    let key=consumers::Key::new(&id,"session","main").unwrap();
    let check=|tag:&str,expected:Option<(&str,i64)>,kept:bool| {
        writer::snapshot(&bed.s,Main,|tx| {
            let epoch=writer::epoch(tx).unwrap();
            let seed=epoch.images.seed(&id,epoch.commit);
            let value=tx.query_row("SELECT key,revision FROM test_file_keys WHERE worktree_id=?",[&id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)));
            let got=match value {Err(Error::QueryReturnedNoRows)=>None,v=>Some(v?)};
            eprintln!("CUT {tag}: row={got:?} kept={}",seed.is_some());
            assert_eq!(got.as_ref().map(|(k,r)|(k.as_str(),*r)),expected);
            assert_eq!(seed.is_some(),kept);
            Ok(())
        }).unwrap();
        assert_eq!(crate::test_news::reread(&bed.s,&id).unwrap().is_some(),kept);
    };
    again(1);
    part(8,"A",Some(8));
    check("whole",Some(("A",8)),false);
    part(9,"B",None);
    check("first",Some(("B",9)),true);
    writer::snapshot(&bed.s,Main,|tx| {
        let epoch=writer::epoch(tx).unwrap();
        let late=Arc::new(cache::Base::load(tx,&key,None)?);
        let mut removal=Removal::new(Worktree{id:id.clone(),root:root.clone()});
        let mut jobs=0;
        while let Some((kind,job))=removal.next(&bed.s,||false).unwrap(){
            let mut work=bed.writers.writer(kind).submit(job).unwrap();
            let status=work.wait_until(Instant::now()+Duration::from_secs(5));
            let Completion::Committed(done)=status else {panic!("removal {status:?}")};
            assert!(removal.wrote(done));
            jobs+=1;assert!(jobs<80);
        }
        eprintln!("CLEAN jobs={jobs}");
        check("deleted",None,false);
        again(2);
        part(1,"C",None);
        epoch.images.keep(&id,epoch.commit,&late);
        check("registered+late prior",Some(("C",1)),false);
        assert_eq!(tx.query_row("SELECT revision FROM test_file_keys WHERE worktree_id=?",[&id],|r|r.get::<_,i64>(0))?,9);
        Ok(())
    }).unwrap();
    part(2,"D",None);
    check("next part",Some(("D",2)),true);
    writer::snapshot(&bed.s,Main,|tx| {
        let epoch=writer::epoch(tx).unwrap();
        let done=std::process::Command::new("python3").arg("-c").arg("import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); assert c.execute(\"update test_file_keys set key='foreign',revision=3 where worktree_id=?\",(sys.argv[2],)).rowcount==1; c.commit();c.close()")
            .arg(bed.s.database(Main).unwrap()).arg(&id).status().unwrap();
        assert!(done.success());
        let late=Arc::new(cache::Base::load(tx,&key,None)?);
        assert_eq!(late.witnesses[0].key.as_deref(),Some("D"));
        check("external commit",Some(("foreign",3)),false);
        epoch.images.keep(&id,epoch.commit,&late);
        check("late decode",Some(("foreign",3)),true);
        Ok(())
    }).unwrap();
    again(3);
    check("registered again",Some(("foreign",3)),false);
}
