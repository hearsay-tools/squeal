import json,tempfile,pathlib,subprocess,re,shutil,hashlib,os
R=pathlib.Path.cwd();T=pathlib.Path('/tmp/review1131-paths');T.mkdir(exist_ok=True)
s=(R/'rust/crates/squeal-daemon/src/service/cleaner/aging.rs').read_text();f=s[s.index('fn remove_log('):s.index('\nfn lists(')].strip()
(T/'head.rs').write_text('use std::{fs,io,path::Path};\n'+f+'\nfn main(){let a:Vec<_>=std::env::args().collect();println!("{:?}",remove_log(Path::new(&a[1]),&a[2]));}')
subprocess.run(['rustc','--edition=2024',str(T/'head.rs'),'-o',str(T/'head')],check=True)
s=(R/'stable/src/core/store/prune.ts').read_text();f=s[s.index('function removeRunLog('):];f=f[:f.index('\n}')+2].replace('(paths: StorePaths, logDir: string): void','(paths, logDir)')
(T/'stable.mjs').write_text("import {resolve,sep} from 'node:path';import {rmSync} from 'node:fs';\n"+f+"\nremoveRunLog({runsDir:process.argv[2]},process.argv[3]);")
for case in ['plain','linked-runs','linked-leaf','replaced-runs','dot','dotdot','empty','nested-id','foreign-logdir','restored-logdir','stable-log']:
 for side in ['head','stable']:
  with tempfile.TemporaryDirectory() as tmp:
   p=pathlib.Path(tmp);runs=p/'runs';runs.mkdir();foreign=p/'foreign';foreign.mkdir();(foreign/'id').mkdir();(foreign/'id/sentinel').write_text('keep');(p/'sibling').mkdir();(p/'sibling/sentinel').write_text('keep')
   (runs/'id').mkdir();(runs/'id/log').write_text('output');id='id';logdir=runs/'id';external=False
   if case=='linked-runs':shutil.rmtree(runs);runs.symlink_to(foreign,True);external=True
   if case=='linked-leaf':shutil.rmtree(runs/'id');(runs/'id').symlink_to(foreign/'id',True)
   if case=='replaced-runs':runs.rename(p/'old-runs');runs.mkdir();(runs/'id').mkdir();(runs/'id/sentinel').write_text('replacement');external=True
   if case in ['dot','dotdot','empty']:id={'dot':'.','dotdot':'..','empty':''}[case];logdir=runs/id
   if case=='nested-id':id='nested/id';(runs/'nested/id').mkdir(parents=True);(runs/'nested/id/log').write_text('nested');logdir=runs/id
   if case in ['foreign-logdir','restored-logdir']:logdir=foreign/'id'
   if case=='stable-log':(runs/'stable-old').mkdir();(runs/'stable-old/log').write_text('stable');id='stable-old';logdir=runs/id
   args=[str(T/'head'),str(runs),id] if side=='head' else ['node',str(T/'stable.mjs'),str(runs),str(logdir)]
   q=subprocess.run(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=10)
   print(json.dumps({'case':case,'side':side,'exit':q.returncode,'foreign_kept':(foreign/'id/sentinel').exists(),'sibling_kept':(p/'sibling/sentinel').exists(),'local_id_kept':(runs/id).exists(),'replacement_sentinel_kept':(runs/'id/sentinel').exists()}),flush=True)
