from pathlib import Path
b=Path('rust/crates/squeal-daemon/src/journal/batch.rs')
helper='''
fn note(msg:String){use std::io::Write as _; let mut f=std::fs::OpenOptions::new().create(true).append(true).open(env!("PROBE_LOG")).unwrap();let _=writeln!(f,"{msg}");}
'''
s=b.read_text().replace('                    let effect = if !revoke {','''                    let count=|| tx.query_row("SELECT count(key) FROM test_file_keys WHERE worktree_id=?",[&id],|row| row.get::<_,i64>(0));
                    let live=if revoke {count()?}else{0};let before=tx.total_changes();
                    let effect = if !revoke {''').replace('                    Ok((\n                        Commit {\n                            cursor: Some(cursor),','''                    if revoke{note(format!("REV {} {} {} {} {} {}",verified,narrow.as_ref().map_or(-1,|v| v.len() as i64),matches!(&effect,Effect::Worktree),tx.total_changes()-before,live,live-count()?));}
                    Ok((
                        Commit {
                            cursor: Some(cursor),''')
assert 'let live=if revoke' in s and 'live-count' in s
b.write_text(s+helper)
b=Path('rust/crates/squeal-engine/src/assembly/confirm.rs');s=b.read_text()
if 'same_checkout(pass)?' in s:
 s=s.replace('if !self.listing.same_checkout(pass)? {','''let t=std::time::Instant::now();let ok=self.listing.same_checkout(pass)?;
        note(format!("STATUS {} {}",t.elapsed().as_micros(),ok));
        if !ok {''').replace('if !same {\n                return Ok(false);','if !same {note("DISK_VETO".into());\n                return Ok(false);')
 b.write_text(s+helper)
