from pathlib import Path
def trace(file,point,cmd):
 p=Path('rust/crates/squeal-'+file+'.rs');s=p.read_text();assert s.count(point)==1,(file,point);s=s.replace(point,'''{use std::io::Write as _;writeln!(std::fs::OpenOptions::new().create(true).append(true).open("/tmp/sync-trace").unwrap(),"{} {}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(),format!('''+cmd+''')).unwrap();}
 '''+point);p.write_text(s)
trace('remote/src/connect/session','let entries = tree_entries(&self.env)?;','"begin"')
trace('remote/src/connect/session','let answer = ch.call(Method::Tree','"tree"')
trace('remote/src/connect/session','let wire = writes.iter()','"written"')
trace('remote/src/connect/session','self.install(ch)','"install"')
trace('remote/src/connect/session','let value = channel.request(Method::Start','"start"')
trace('remote/src/connect/session','Ok(RemoteHost {','"started"')
trace('engine/src/assembly/drive','let host = match self.remote.prepared.remove(&part)','"activated"')
