import os,sys,subprocess,pathlib,time,json,sqlite3,shutil,signal,contextlib
R=pathlib.Path.cwd(); STORE=pathlib.Path('/tmp/disk1154'); OUT=R/'evidence';OUT.mkdir(exist_ok=True)
assert os.path.ismount(STORE) and os.statvfs(STORE).f_blocks*os.statvfs(STORE).f_frsize<=70*1024*1024
bins={'native':[str(R/'rust/target/debug/squeal')],'250':[str(R/'bin250/squeal')],'stable':['node',str(R/'stable/plugins/claude-code/dist/cli/squeal.mjs')]}
def free():s=os.statvfs(STORE);return s.f_bavail*s.f_frsize
def fill(p):
 with p.open('wb',buffering=0) as f:
  while free()>0:
   try:f.write(b'x'*min(1024*1024,free()))
   except OSError:break
 assert free()==0
errors=[]
for room in [0,8192,400*1024]:
 home=STORE/str(room);home.mkdir();repo=home/'repo';repo.mkdir();scratch=home/'scratch';scratch.mkdir();filler=home/'filler'
 env=dict(PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(scratch),XDG_RUNTIME_DIR=str(scratch),XDG_CONFIG_HOME=str(home/'.config'));cli=bins['native']
 def call(*args):return subprocess.run(cli+list(args),cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=12,text=True)
 subprocess.run(['git','init','-q',str(repo)],check=True)
 (repo/'squeal.config.json').write_text('{}');d=repo/'.git/squeal';d.mkdir();store=d/'store.sqlite';before=b'x'*500;store.write_bytes(before)
 def saves():return list(d.glob('store.sqlite.corrupt-*'))
 try:
  fill(filler);os.truncate(filler,filler.stat().st_size-room)
  for n in range(20):
   x=call('start');print('TRY',room,n,x.returncode,len(saves()),store.read_bytes()==before,free(),x.stderr.strip(),flush=True)
   if x.returncode==0 or store.read_bytes()!=before or saves():errors.append((room,n))
   if x.returncode==0:call('stop');break
  filler.unlink();x=call('start');s=saves();good=x.returncode==0 and len(s)==1 and s[0].read_bytes()==before
  status=call('status','--notes'); print('FREED',room,len(s),good,x.returncode,status.returncode,x.stderr[:160],flush=True)
  if not good or status.returncode!=0:errors.append((room,'freed'))
 finally:
  filler.unlink(missing_ok=True);call('stop');shutil.rmtree(home,ignore_errors=True)
assert not errors,errors
