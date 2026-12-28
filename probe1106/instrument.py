from pathlib import Path
def trace(file,point,cmd):
 p=Path('rust/crates/squeal-'+file+'.rs');s=p.read_text();assert s.count(point)==1,(file,point);s=s.replace(point,'''{use std::io::Write as _;writeln!(std::fs::OpenOptions::new().create(true).append(true).open("/tmp/sync-trace").unwrap(),"{} {}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(),format!('''+cmd+''')).unwrap();}
 '''+point);p.write_text(s)
trace('engine/src/assembly/writer','let changed = batch.changed();','"ack state={:?}, active={} prepared={} restart={} first={} changed={} impact={} edits={:?}",std::mem::discriminant(&self.state),self.hosts.len(),self.remote.prepared.len(),self.restart,batch.first,batch.changed(),batch.impact.is_some(),rev.changes().iter().map(|c|String::from_utf8_lossy(self.ledger.paths().resolve(c.path).unwrap())).collect::<Vec<_>>()')
trace('engine/src/assembly/drive','let host = match self.remote.prepared.remove(&part)','"activate host prepared={}",self.remote.prepared.len()')
trace('engine/src/assembly/drive','self.retire_hosts()?;','"retire {} prepared={}",self.hosts.len(),self.remote.prepared.len()')
trace('remote/src/connect/session','let answer = ch.call(Method::Tree','"tree {:?}",entries.iter().map(|e|&e.path).collect::<Vec<_>>()')
trace('remote/src/connect/adapter','self.launch.line(invalidate_line(paths, &writes));','"send {}",invalidate_line(paths,&writes)')
trace('remote/src/lane/planning','if s.session.is_some() || s.connecting {','"invalidate {:?}, live {}, connecting {}",items,s.session.is_some(),s.connecting')
