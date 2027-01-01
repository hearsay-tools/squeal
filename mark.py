from pathlib import Path
D=Path('rust/crates/squeal-engine/src/assembly')
def add(file,key,msg):
 p=D/(file+'.rs'); s=p.read_text(); assert s.count(key)==1, key
 s=s.replace(key,key+'''\n{use std::io::Write as _; if let Ok(mut log)=std::fs::OpenOptions::new().append(true).create(true).open(std::env::current_exe().unwrap().with_extension("log")){let _=writeln!(log, "{} '''+msg.replace('@','",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(),')+''');}}\n''');p.write_text(s)
add('run/claims','f.not_started = call.is_err();','start {} {:?} {:?}@f.sequence, f.tier.kind, f.files.iter().map(|x|&x.path).collect::<Vec<_>>()')
add('run/poll','f.keeps = f.weight();','end {} {}@f.sequence,f.clean()')
add('first/aside','f.aside = true;','aside {} {}@f.sequence,f.waited')
add('run','self.inventory.record_selection(&f, batch);','judge {} {} {:?}@f.sequence, f.waited, batch.files.iter().map(|x|(&x.file.path,format!("{:?}",x.decision),x.transitions.len(),x.states.first().map(|s|format!("{:?}",s.outcome)).unwrap_or_default())).collect::<Vec<_>>()')
add('writer','if let Some(mut next) = self.publishing.take() {','list {}@next.partial')
