import pathlib,sys
root=pathlib.Path(sys.argv[1]); side=sys.argv[2]
p=root/'rust/crates/squeal-engine/src/assembly/mod.rs'
s=p.read_text()
for old,new in [('whole_listing: 200,','whole_listing: 2,'),('long_listing: LONG_LISTING,','long_listing: 0,')]:
 assert s.count(old)==1,(p,old);s=s.replace(old,new,1)
p.write_text(s);assert 'whole_listing: 2,' in p.read_text()
if side=='head':
 p=root/'rust/crates/squeal-daemon/src/journal/batch.rs'
 s=p.read_text()
 anchor='                let first = (self.unlooked && !partial).then(|| self.incarnation.clone());'
 captured=anchor+'\n                let review_trace = engine.analysis_environment().0.vars().get(std::ffi::OsStr::new("SQUEAL_REVIEW_PARTIAL_TRACE")).cloned();'
 assert s.count(anchor)==1;s=s.replace(anchor,captured,1)
 old='                        results::reclassify_partial(tx, &id)?;' 
 new=old+'''
                        if let Some(path) = &review_trace {
                            let (nulls, keyed): (i64, i64) = tx.query_row(
                                "SELECT count(*) FILTER(WHERE key IS NULL),count(*) FILTER(WHERE key IS NOT NULL) FROM test_file_keys WHERE worktree_id=?", [&id], |r| Ok((r.get(0)?,r.get(1)?)))?;
                            let line = format!("{revision} {nulls} {keyed}\\n");
                            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("probe trace open");
                            std::io::Write::write_all(&mut f, line.as_bytes()).expect("probe trace write");
                        }'''
 assert s.count(old)==1;s=s.replace(old,new,1);p.write_text(s);assert s.count('SQUEAL_REVIEW_PARTIAL_TRACE')==1
