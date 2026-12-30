from pathlib import Path
# Probe-only stamps; neither the queue nor any clock is changed.
def edit(file,token,replace):
 p=Path('crates')/file;s=p.read_text();assert s.count(token)==1,(file,token);p.write_text(s.replace(token,replace))
def stamp(expr):
 return '''{use std::io::Write as _;let _=std::fs::OpenOptions::new().append(true).create(true).open(env!("PROBE")).unwrap().write_all(format!("{} {}\\n",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(),format!('''+expr+''')).as_bytes());}\n'''
def before(file,token,expr):edit(file,token,stamp(expr)+token)
before('squeal-engine/src/assembly/learn.rs','let shared = growth.shared;', '"ARRIVE files={} routed={} learned={} shared={} known={}",self.flights[n].files.len(),self.flights[n].routed,growth.files.len(),growth.shared,known')
before('squeal-daemon/src/journal/batch.rs','results::invalidate(tx, &id, None)?;', '"FULL revision {} verified={} narrow={}",id,verified,narrow.is_some()')
before('squeal-daemon/src/results/inventory.rs','    handover.finish(tx)?;\n    withdraw(&mut tx.prepare(WITHDRAW)?, worktree, None)?;', '"NULLED {} {}",worktree,changed')
token='let (whole, rows) = (committed - start, db.total_changes() - before);'
edit('squeal-daemon/src/writer/transaction.rs',token,token+'if rows>1 { '+stamp('"WRITE {} {} {}",job.kind,rows,whole.as_millis()')+'}')
file='squeal-cli/src/status_wait/live.rs'
edit(file, 'let r = op(self.root.clone(), self.registration.clone());\n        socket::call(', '''let r = op(self.root.clone(), self.registration.clone());
 let kind=match &r {Request::Checkpoint{query,..} if query.selection=>"readers",Request::Checkpoint{..}=>"checkpoint",Request::Refresh{..}=>"refresh",Request::Status{..}=>"status",_=>"explicit"};let began=Instant::now();let response=socket::call(''')
token='.map_err(|e| serving::owned(e, self.ours))'
edit(file,token,token+';'+stamp('"RPC {} {} {} {:?}",std::process::id(),kind,began.elapsed().as_millis(),response.as_ref().err().map(|e|e.kind())')+'response')
token='let mut synced = checked && store.unchanged(&selected);'
edit('squeal-cli/src/status_wait/mod.rs',token,token+stamp('"PASS {} elapsed={} ready={} before={} proof={} still={:?} gap={} checked={} synced={} readers={} pending={}",std::process::id(),pass.elapsed().as_millis(),yes(&obs["ready"]),before.is_some(),proof.is_some(),still,phase_gap,checked,synced,readers.len(),selected.readers_pending'))
