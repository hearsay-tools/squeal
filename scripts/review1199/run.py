
import pathlib,subprocess,os,shutil,time,json
ROOT=pathlib.Path.cwd(); SCRATCH=pathlib.Path(os.environ['REVIEW_SCRATCH']); KIND=os.environ['KIND']
HEAD='d496168dc65bfa82e9749368a93085517936b841'; BASE='9ccf0532af1b804653e4665a830b75d497a20989'
def run(args,cwd=ROOT,env=None,required=True,log=None):
 print('COMMAND',str(cwd.relative_to(ROOT)) if cwd.is_relative_to(ROOT) else cwd.name, ' '.join(map(str,args)),flush=True)
 if log:
  with open(log,'w') as f: r=subprocess.run(args,cwd=cwd,env=env,stdout=f,stderr=subprocess.STDOUT)
  print(pathlib.Path(log).read_text(),flush=True)
 else:r=subprocess.run(args,cwd=cwd,env=env)
 print('EXIT',r.returncode,flush=True)
 if required and r.returncode:raise SystemExit(r.returncode)
 return r.returncode

def exact(sha,label,probe=False):
 run(['git','fetch','--depth=1','origin',sha]);d=SCRATCH/label;d.mkdir()
 archive=subprocess.run(['git','archive',sha],stdout=subprocess.PIPE,check=True).stdout
 subprocess.run(['tar','-x','-C',str(d)],input=archive,check=True)
 # Source fixture bundle points into this tree. Only JS build output is copied.
 shutil.copytree(ROOT/'plugins/claude-code/dist',d/'plugins/claude-code/dist',dirs_exist_ok=True)
 (d/'node_modules').symlink_to(ROOT/'node_modules',target_is_directory=True)
 if probe:
  for f in ['rust/crates/squeal-daemon/src/lib.rs','rust/crates/squeal-daemon/src/writer/transaction.rs','rust/crates/squeal-daemon/tests/common/engine/journal.rs','rust/crates/squeal-daemon/tests/review1199.rs']:
   shutil.copy2(ROOT/f,d/f)
 print('EXACT SHIPPING SHA',sha,'probe additions',probe,flush=True)
 return d

env=os.environ.copy();env['SQUEAL_BIN']=str(ROOT/'rust/target/debug/squeal')
if KIND=='delta':
 run(['cargo','test','--locked','-p','squeal-daemon','--features','dev-harness','--lib','review1199::wrong_pass_random_interleavings','--','--ignored','--nocapture','--test-threads=1'],ROOT/'rust',env=env)
 run(['cargo','test','--locked','-p','squeal-daemon','--features','dev-harness','--lib','--','journal::tests::replay::','registration::drive::runner_notes::','--nocapture','--test-threads=1'],ROOT/'rust',env=env)
elif KIND=='random':
 cmd=['cargo','test','--locked','-p','squeal-daemon','--features','dev-harness','--lib','review1199::wrong_pass_random_interleavings','--','--ignored','--nocapture','--test-threads=1']
 run(cmd,ROOT/'rust',env=env)
 if os.environ['REVIEW_SEED']=='1199':
  # The same oracle must reject a narrow withdrawal that forgot its file.
  f=ROOT/'rust/crates/squeal-daemon/src/journal/batch.rs';old=f.read_text();new=old.replace('results::invalidate_files(tx, &id, files)?;','results::invalidate_files(tx, &id, &[])?;',1);assert new!=old;f.write_text(new)
  try:
   log=SCRATCH/'negative-control.log';code=run(cmd,ROOT/'rust',env=env,required=False,log=log)
   output=log.read_text();assert code!=0 and ('WRONG_PASS' in output), 'control failed to reject injected wrong pass'
   print('NEGATIVE CONTROL caught injected missing-file withdrawal',flush=True)
  finally:f.write_text(old)
elif KIND=='watch':
 run(['cargo','test','--locked','-p','squeal-engine','--lib','review1199::','--','--nocapture','--test-threads=1'],ROOT/'rust',env=env)
 run(['cargo','test','--locked','-p','squeal-watch','--lib','review1199::','--','--nocapture','--test-threads=1'],ROOT/'rust',env=env)
 if os.uname().sysname=='Linux':run(['cargo','test','--locked','-p','squeal-watch','--lib','limits::','--','--nocapture','--test-threads=1'],ROOT/'rust',env=env)
elif KIND.startswith('wider-'):
 sha=HEAD if KIND=='wider-head' else BASE;tree=exact(sha,KIND)
 run(['cargo','build','--locked','-p','squeal-cli'],tree/'rust',env=env)
 env['SQUEAL_BIN']=str(ROOT/'rust/target/debug/squeal')
 # Existing broad regression groups, unchanged product source, every matching
 # ignored and ordinary case. Do not retry a failing product result.
 run(['cargo','test','--locked','--no-fail-fast','-p','squeal-daemon','-p','squeal-engine','--features','squeal-daemon/dev-harness','--','journal::','registration::','boundary::','growth::','assembly::','--include-ignored','--test-threads=1'],tree/'rust',env=env,log=SCRATCH/(KIND+'.log'))
elif KIND=='measure':
 trees={name:exact(sha,name,True) for name,sha in [('base',BASE),('head',HEAD)]}
 for pair in range(3):
  for name in (['base','head'] if pair%2==0 else ['head','base']):
   print('MEASUREMENT PAIR',pair+1,name,flush=True)
   run(['cargo','test','--locked','-p','squeal-daemon','--features','dev-harness','--lib','review1199::measurement_single_file_with_joined_worktrees','--','--ignored','--nocapture','--test-threads=1'],trees[name]/'rust',env=env,log=SCRATCH/f'measure-{pair+1}-{name}.log')
else:raise ValueError(KIND)
print('REVIEW PROBE COMPLETE',KIND,flush=True)
