from pathlib import Path
root=Path('rust/crates/squeal-daemon/src/context');q=root/'quiet.rs';w=root/'warning.rs'
def log(fmt,expr):
 return '''{use std::io::Write;let mut f=std::fs::OpenOptions::new().create(true).append(true).open(concat!(env!("TMPDIR"),"/q83")).unwrap();writeln!(f,"'''+fmt+'''{}",'''+expr+''').unwrap();}'''
s=q.read_text();k='        let mut rows = q.query([&self.id])?;';assert s.count(k)==1;s=s.replace(k,k+'let mut scanned=0usize;').replace('            listed = true;', '            listed = true;scanned+=1;').replace('        let unread = paths',log('full','scanned')+'\n        let unread = paths');q.write_text(s)
s=w.read_text();k='            for (file, closure) in status.keys.iter().zip(paths_by_file) {';assert s.count(k)==1;s=s.replace(k,log('keys','status.keys.len()')+'\n'+k).replace('configuration = environments(tx, &self.id)?;', 'configuration = environments(tx, &self.id)?;'+log('env','configuration.len()'));w.write_text(s)
k='let configuration = warning::environments(tx, &self.id)?;'
s=q.read_text().replace(k,k+log('quick','configuration.len()')).replace('scanned+=1;',"scanned+=1;"+"if scanned==1 {"+log('row','scanned')+'}')
q.write_text(s)
