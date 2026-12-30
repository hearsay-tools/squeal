
#[test]
fn review_1235() {
    let planted = std::env::var_os("MISSING_TOUCH").is_some();
    for seed in 12350..12360 {
        let mut r = Random::seeded(seed);
        let mut bed = Bed::new();
        let (mut warm_reads,mut files,mut recs) = (0,0,0);
        for step in 0..=96 {
            match step {
                0 => (),
                1 => {
                    bed.revision=2;
                    bed.submit("w",|tx| {
                        tx.execute("UPDATE test_file_keys SET revision=2 WHERE worktree_id='w'",[])?;
                        Ok(Effect::Files{dirty:vec![],inventory:Some(2)})
                    });
                }
                2 | 4 => {
                    bed.revision+=1;
                    let rev=bed.revision;
                    let listed=if step==2 {["a.js","b.js"]} else {["b.js","d.js"]};
                    bed.submit("w",move |tx| {
                        let mut dirty=vec![];
                        for path in listed {
                            assert_eq!(tx.execute("UPDATE test_file_keys SET revision=? WHERE worktree_id='w' AND path=?",rusqlite::params![rev,path])?,1);
                            if !planted || path!="a.js" {dirty.push(TestFileRef::new("p",path));}
                        }
                        Ok(Effect::Files{dirty,inventory:None})
                    });
                }
                3 => bed.submit("peer", |tx| {
                    results::invalidate_files(tx,"peer",&[TestFileRef::new("p","a.js")])?;
                    Ok(Effect::Files{dirty:vec![TestFileRef::new("p","a.js")],inventory:None})
                }),
                5 => {
                    let job=Job::new("w", Priority::Ledger, |tx| {
                        tx.execute_batch("UPDATE test_file_keys SET revision=99; CREATE TEMP TABLE parent(id INTEGER PRIMARY KEY); CREATE TEMP TABLE child(id INTEGER REFERENCES parent(id) DEFERRABLE INITIALLY DEFERRED); INSERT INTO child VALUES(1);")?;
                        Ok(42)
                    });
                    let got=bed.writers.writer(Main).submit(job).unwrap().wait_until(Instant::now()+Duration::from_secs(5));
                    let Completion::RolledBack{error,..}=got else {panic!("commit failure not caught")};
                    eprintln!("FAILED COMMIT {error}");
                    assert!(error.to_string().contains("FOREIGN KEY"));
                }
                6 => bed.submit("w", |tx| {results::invalidate(tx,"w",None)?;Ok(Effect::Worktree)}),
                7 => bed.submit("w", |tx| {
                    tx.execute("UPDATE test_file_keys SET key='C',revision=5 WHERE worktree_id='w' AND path='a.js'",[])?;
                    results::reclassify_partial(tx,"w")?;
                    Ok(Effect::Verified)
                }),
                8 => {
                    bed.revision=5;
                    bed.db.execute("UPDATE test_file_keys SET key='foreign' WHERE path='x.js'",[]).unwrap();
                }
                _ => if r.below(3)==0 {eprintln!("OP first");bed.first_part(&mut r)} else {bed.commit(&mut r)},
            }
            for i in [0,3] {
                let pin=bed.pins[i].clone();
                let root=r_of(&pin);
                writer::snapshot(&bed.s.clone(), Main, |tx| {
                    let ep=writer::epoch(tx).unwrap();
                    let held=ep.images.seed(root, ep.commit);
                    if step==5 || step==8 || (root=="w" && (step==6 || step==7)) {assert!(held.is_none());}
                    warm_reads+=usize::from(held.is_some());
                    let warm=cache::Base::load(tx,pin.key(),held.as_ref())?;
                    let cold=cache::Base::load(tx,pin.key(),None)?;
                    let mut raw=tx.prepare("SELECT project,path,key,revision FROM test_file_keys WHERE worktree_id=? ORDER BY project,path")?;
                    let rows=raw.query_map([root],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,Option<String>>(2)?,row.get::<_,i64>(3)?)))?.collect::<Result<Vec<_>>>()?;
                    assert_eq!(warm.witnesses.len(),rows.len());
                    assert_eq!(cold.witnesses.len(),rows.len());
                    assert_eq!(warm.records.len(),cold.records.len());
                    let mut output=vec![];
                    for ((a,b),(project,path,key,rev)) in warm.witnesses.iter().zip(&cold.witnesses).zip(rows) {
                        let per=|base:&cache::Base,w:&cache::Witness| -> Result<[u8;32]> {
                            let mut h=Budget::default();
                            for record in &base.records {
                                if record.1.check.test_path==path && record.1.check.project==project {record.0.replay(&mut h,None)?;}
                            }
                            w.replay(&mut h,base.revision)?;
                            Ok(h.finish())
                        };
                        let left=per(&warm,a)?; let right=per(&cold,b)?;
                        let actual=a.feed.review_revision().max(warm.revision.unwrap_or(i64::MIN));
                        assert_eq!((&a.file.project,&a.file.path,&a.key),(&project,&path,&key));
                        assert_eq!(b.feed.review_revision(),rev);
                        assert!(actual==rev && left==right,"MISSED seed={seed} step={step} file={path} kept={actual} store={rev} hashes={:02x?}/{:02x?}",&left[..4],&right[..4]);
                        output.push(format!("{path}:{rev}:{:02x?}",&left[..3]));
                        files+=1;
                    }
                    recs+=warm.records.len();
                    let got=read(tx,&pin,5,None)?;
                    let (_,expected)=cache::scan(tx,&pin,None)?;
                    same(&got.rows,&expected);
                    assert_eq!(cache::digest(tx,&guard(&pin))?,expected.guard.digest);
                    bed.facts(tx,root);
                    if step<10 || step%24==0 {eprintln!("ROW {seed} {step} {root} warm={} {}",held.is_some(),output.join(" "));}
                    Ok(())
                }).unwrap();
            }
        }
        eprintln!("SERIES seed={seed} cuts=194 warm={warm_reads} files={files} records={recs}");
    }
}
