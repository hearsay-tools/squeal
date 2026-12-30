import sys,json,os
from pathlib import Path as P
side=sys.argv[1]; base=P('rust/crates/squeal-engine/src'); asm=base/'assembly'; out=P(os.environ['RUNNER_TEMP'])
names=[]
def count(name):
 if name not in names:names.append(name)
 return f'crate::cnt({names.index(name)});'
for file,fns in {'../revision/disk':'stat hash','drive':'step_with_load','writer':'stage observe full_pass accept_pass','quiet':'plan installs environment_moved','first_look':'installs note_began','run':'finish_after accept_results','install_wait':'stamp has_packages moved manifest installed read check_install'}.items():
 p=asm/(file+'.rs')
 if not p.exists():continue
 s=p.read_text()
 for fn in fns.split():
  off=s.index('{',s.index('fn '+fn+'('))+1
  s=s[:off]+count(file+'_'+fn)+s[off:]
 if file=='quiet':
  off=s.index('self.refresh_routes();',s.index('fn plan('));s=s[:off]+count('plan_uncached')+s[off:]
 if file=='writer':
  for tag,expr in [('full','batch.reconcile'),('hint','!batch.paths.is_empty()')]:
   off=s.index('{',s.index('fn stage('))+1
   s=s[:off]+'if '+expr+'{'+count(tag)+'}'+s[off:]
 if file=='install_wait':
  for a,b,n in [('dir.join(p).is_file()',None,'is_file'),('e.is_ok_and(|e| !e.file_name().as_encoded_bytes().starts_with(b"."))',None,'entry'),('fs::read(&path)',None,'read_file'),('fs::read_dir(dir)',None,'read_dir')]:
   s=s.replace(a,'{'+count(n)+a+'}')
 p.write_text(s)
with (base/'lib.rs').open('a') as f:f.write('''
fn cnt(index: usize) {
 use std::sync::{OnceLock,atomic::{AtomicU64,Ordering}};
 use std::os::unix::fs::FileExt;
 static COUNTS:[AtomicU64;64]=[const {AtomicU64::new(0)};64];
 static OUT:OnceLock<std::fs::File>=OnceLock::new();
 if index<2 {COUNTS[index].fetch_add(1,Ordering::Relaxed);return;}
 let f=OUT.get_or_init(||std::fs::File::create(format!("'''+str(out)+'/'+side+'''-{}.counts",std::process::id())).unwrap());
 if index==2 {for i in 0..2 {f.write_at(&COUNTS[i].load(Ordering::Relaxed).to_le_bytes(),i as u64*8).unwrap();}}
 let c=COUNTS[index].fetch_add(1,Ordering::Relaxed)+1;
 f.write_at(&c.to_le_bytes(),index as u64*8).unwrap();
}
''')
(out/(side+'.names')).write_text(json.dumps(names))
