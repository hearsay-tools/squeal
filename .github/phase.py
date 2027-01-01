from pathlib import Path
src=Path('crates/squeal-engine/src')
def add(file,before,line):
 p=src/file; raw=p.read_text(); assert raw.count(before)==1, file;p.write_text(raw.replace(before,line+'\n'+before))
with (src/'lib.rs').open('a') as f:f.write(r'''
pub(crate) fn timed_edit(root:&std::path::Path,phase:&str){
 use std::{fs,time::{SystemTime,UNIX_EPOCH}};
 let Some(b)=root.parent() else {return};let name=root.file_name().unwrap().to_string_lossy();
 let arm=b.join(format!("{name}.{phase}"));
 let Ok(path)=fs::read_to_string(&arm) else {return};
 let dst=root.join(path.trim());let tick=|| SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros();let now=tick();
 fs::rename(&arm,b.join(format!("{name}.fired"))).unwrap();
 if phase=="late"{std::thread::sleep(std::time::Duration::from_millis(100));}
 if path.starts_with("out/swap/") {fs::rename(root.join("out/swap"),b.join(format!("{name}.old"))).unwrap();fs::rename(b.join(format!("{name}.next")),root.join("out/swap")).unwrap();} else {fs::write(&dst,"bad").unwrap();}
 fs::write(b.join(format!("{name}.time")),format!("{} {} {}",phase,now,tick())).unwrap();
}
''')
add('assembly/learn.rs','        let learned = Value::Object(evidence);','        for p in ["end","late"] {crate::timed_edit(self.reg.env.root(),p);}')
helper=(src/'lib.rs').read_text().split('pub(crate) fn timed_edit(')[1]
src=Path('crates/squeal-watch/src')
with (src/'lib.rs').open('a') as f:f.write('\npub(crate) fn timed_edit('+helper)
add('native.rs','            let old = std::mem::replace(&mut self.feed.spec, spec);','            crate::timed_edit(&self.root,"grow");')
p=src/'native.rs';s=p.read_text();p.write_text(s.replace('        let at = self.feed.came.tick();\n        let Some(native)', '        crate::timed_edit(&self.root,"more");\n        let at = self.feed.came.tick();\n        let Some(native)'))
