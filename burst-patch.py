from pathlib import Path
b=Path('rust/crates/squeal-daemon/src/journal/batch.rs')
helper='''
fn note(msg:String){use std::io::Write as _; let mut f=std::fs::OpenOptions::new().create(true).append(true).open(env!("PROBE_LOG")).unwrap();let _=f.write_all(format!("{msg}\n").as_bytes());}
'''
s=b.read_text().replace('                    let effect = if !revoke {','''                    let count=|| tx.query_row("SELECT count(key) FROM test_file_keys WHERE worktree_id=?",[&id],|row| row.get::<_,i64>(0));
                    let live=if revoke {count()?}else{0};let before=tx.total_changes();
                    let effect = if !revoke {''').replace('                    Ok((\n                        Commit {\n                            cursor: Some(cursor),','''                    if revoke{note(format!("REV {} {} {} {} {} {}",verified,narrow.as_ref().map_or(-1,|v| v.len() as i64),matches!(&effect,Effect::Worktree),tx.total_changes()-before,live,live-count()?));}
                    Ok((
                        Commit {
                            cursor: Some(cursor),''')
assert 'let live=if revoke' in s and 'live-count' in s
b.write_text(s+helper)
b=Path('rust/crates/squeal-engine/src/assembly/writer.rs')
s=b.read_text();line='        let stage = batch.pass.revision();'
assert line in s
s=s.replace(line,line+"""
        if stage.number().is_some(){note(format!("PROOF {} {} {} {} {} {} {} {}",self.inventory.index.is_some(),self.inventory.index.as_ref().is_some_and(|i| i.fresh(&self.ledger)),batch.impact.is_some(),batch.environment_confirmed,self.can_confirm_refresh(),self.inventory.partial,self.restart,self.ledger.epoch()));}
""",1)
b.write_text(s+helper)
b=Path('rust/crates/squeal-daemon/src/writer/transaction.rs');s=b.read_text()
line='self.queue.record(&job, whole, rows, false);'
assert line in s
s=s.replace(line,"""if rows>0 && self.store.kind.file_name()=="store.sqlite" {note(format!("TX {} {} {}",job.kind,rows,whole.as_micros()));}
                    """+line)
b.write_text(s+helper)
