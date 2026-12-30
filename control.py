import json,sqlite3,os,subprocess as sp,time,sys,collections,tempfile
from pathlib import Path
root=Path.cwd()
import concurrent.futures
tmp=Path(os.environ['RUNNER_TEMP'])
clock=time.monotonic
hz=os.sysconf('SC_CLK_TCK')
def run(*a,timeout=120,**kwargs):
 return sp.run(a,timeout=timeout,stdout=sp.DEVNULL,stderr=sp.DEVNULL,**kwargs).returncode
def silent(*a):return sp.check_output(a,stderr=sp.DEVNULL,timeout=60).decode().strip()
def db():
 d=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True,timeout=2)
 d.execute('pragma query_only=ON')
 return d
def setup(name,sha):
 path=tmp/name
 path.mkdir();os.chdir(path)
 assert run('git','init','-q')==0
 assert run('git','remote','add','origin',f'https://github.com/hearsay-tools/{name}.git')==0
 assert run('git','fetch','--depth','50','origin',sha)==0
 assert run('git','checkout','--detach',sha)==0
 assert Path('squeal.config.json').is_file()
 ver=json.loads(Path('package.json').read_text())['packageManager'].split('+')[0]
 print('install',run('npm','install','-g',ver))
 assert run('pnpm','install','--frozen-lockfile',timeout=200)==0
 if name=='squawk':
  assert run('git','fetch','--depth','1','origin','refs/squeal/'+sha)==0
  f=silent('git','ls-tree','-r','--name-only','FETCH_HEAD').splitlines()[0]
  with (tmp/'export.bin').open('wb') as out:sp.run(['git','cat-file','blob','FETCH_HEAD:'+f],stdout=out,stderr=sp.DEVNULL,check=True,timeout=60)
 os.chdir(root)
 return path

def measure(path,probe):
 import uuid,hashlib
 session=str(uuid.uuid4())
 print('start',run(*cli,'start',timeout=150))
 payload=json.dumps(dict(session_id=session,transcript_path='/dev/null',cwd=str(path),hook_event_name='SessionStart',source='startup')).encode()
 hook=hooks('session-start')
 rc=run(*hook,input=payload)
 print('hook',rc);assert rc==0
 d=db()
 for _ in range(60):
  if d.execute('select 1 from consumers where session_id=?',(session,)).fetchone():break
  time.sleep(.25)
 else:raise RuntimeError('registration')
 print('registered',1)
 rc=run(*cli,'import',tmp/'export.bin',timeout=240);print('import',rc);assert rc==0
 def stats():
  return d.execute('''select count(*),count(key),count(pending),(select count(*) from results),(select count(*) from known_states where validity='current'),(select max(number) from revisions) from test_file_keys''').fetchone()
 for _ in range(150):
  time.sleep(2);s=stats()
  if s[1]>2000 and s[3]>40000:break
 else:print('listing failed',s);raise RuntimeError('listing')
 tests=[Path(r[0]) for r in d.execute('select distinct path from test_file_keys where key is not null order by path') if r[0].endswith(('.test.ts','.test.js','.test.mjs','.test.tsx')) and Path(r[0]).is_file() and not Path(r[0]).is_symlink()]
 tests=sorted(tests,key=lambda p:(p.stat().st_size,str(p)))
 assert len(tests)>13
 print('seed',run(*cli,'status','--wait','90000',*tests[10:13],timeout=115))
 for _ in range(90):
  time.sleep(1);s=stats()
  if s[1]>2000 and s[3]>40000 and s[2]==0:break
 print('baseline',stats());time.sleep(3)
 # A digest, not paths, to check that the nine jobs cover identical edits.
 signature=hashlib.sha256(b'\0'.join(os.fsencode(p) for p in tests[:10])).hexdigest()
 if not probe:print('selection',signature)
 print('initial',len(tests))
 def status():
  a=clock();p=sp.run([*cli,'status','--json'],capture_output=True,timeout=12);b=clock()
  try:
   v=json.loads(p.stdout); n=v['testFileCounts'];ph=v.get('testFilesByPhase') or {}
   return dict(rev=v['revision'],listed=v.get('testFilesListed',True),part=v.get('runnerPartPending',False),daemon=(v.get('daemon') or {}).get('state'),n=n,ph=ph,latency=round((b-a)*1000))
  except Exception:
   print('no-status',p.returncode,len(p.stdout),len(p.stderr));raise
 def details():
  o={}
  for k,query in [ ('keys','select pending,count(*),count(key),min(revision),max(revision) from test_file_keys group by pending'), ('known','select validity,pending_phase,count(*) from known_states group by 1,2'),('runs','select end_state,count(*),max(revision) from runs group by 1'),('refined',"select max(cast(value as integer)) from meta where key glob 'refined.*'"),('journal','select number,trigger,length(changes) from revisions order by number desc limit 6'),('heartbeat',"select daemon_version,unixepoch()*1000-daemon_heartbeat_at from worktrees limit 1"),('unlooked',"select count(*) from meta where key like '%.unlooked'")]:
   try:o[k]=d.execute(query).fetchall()
   except sqlite3.Error:o[k]=None
  return o
 def score(s):return s['n']['current']+s['ph'].get('running',0)
 baseline=status();base=score(baseline);target=stats()[1];print('SEED',baseline,details())
 assert target>2000 and len(tests)>155
 def dohook(p):
  call=dict(tool_name='Edit',tool_input=dict(file_path=str(p.absolute())),tool_response=dict(success=True))
  body=json.dumps(dict(session_id=session,transcript_path='/dev/null',cwd=str(path),hook_event_name='PostToolBatch',tool_calls=[call])).encode()
  return run(*hooks('post-tool-batch'),input=body,timeout=15)
 def named(p,wait=False):
  q=sp.run([*cli,'status','--json',*(['--wait=15000'] if wait else []),str(p)],timeout=30,capture_output=True)
  try:
   data=json.loads(q.stdout);sel=data.get('selection') or data;v=sel.get('verdict') or {}
   return dict(code=q.returncode,judged=v.get('testFiles'),unlisted=v.get('unlisted'),states=v.get('byClass'),result=sel.get('result'),complete=sel.get('complete'),unmatched=len(sel.get('unmatched',[])),paths=[(r.get('kind'),r.get('selects')) for r in sel.get('paths',[])])
  except (ValueError,TypeError):return dict(code=q.returncode,size=len(q.stdout))
 # Select the exact paths from the original release, even if an old version has a different initial list.
 tracked=[Path(p) for p in silent('git','ls-files').splitlines() if p.endswith(('.test.ts','.test.js','.test.mjs','.test.tsx')) and Path(p).is_file() and not Path(p).is_symlink()]
 ordered=sorted(tracked,key=lambda p:(p.stat().st_size,str(p)))
 files=ordered[120:125] if case=='threeSlow' else ordered[130:135]
 sig=hashlib.sha256(b'\0'.join(os.fsencode(p) for p in files)).hexdigest()[:16]
 assert sig==('109886c399ec2b62' if case=='threeSlow' else '6a59a4834cc65506'),sig
 if case=='one':files=files[:1]
 if case=='each':files=files[trial:trial+1]
 gaps=[311,238,435,356] if case=='elevenMixed' else [500]*4
 source=Path('packages/contract/src/automation-schedule.ts');test=source.with_name('automation-schedule.test.ts')
 assert source.is_file() and test.is_file()
 def present(p):return d.execute('select count(*) from test_file_keys where path=?',(str(p),)).fetchone()[0]
 rows=stats()[0];assert present(test) and all(present(p) for p in files)
 if case=='late':time.sleep(60)
 if case=='early' and version==254 and trial==0:print('BEFORE',json.dumps(named(source)))
 times=[];jobs=[]
 with concurrent.futures.ThreadPoolExecutor(5) as pool:
  for j,p in enumerate(files):
   if j:time.sleep(max(0,times[-1]+gaps[j-1]/1000-clock()))
   with p.open('ab') as out:out.write(b'\n// measurement burst\n')
   times.append(clock());jobs.append(pool.submit(dohook,p))
  saved=times[-1];delta=lambda:round(1000*(clock()-saved));observations=[];minimum=rows;listed_min=rows
  while True:
   s=status();ms=delta();total,live,pend,_,_,rev=stats();minimum=min(minimum,total)
   if s['listed'] and not s['part']:listed_min=min(listed_min,sum(s['n'].values()))
   current=[total,live,pend,rev,sum(s['n'].values()),s['listed'],s['part']]
   if not observations or observations[-1][1]!=current:observations.append([ms,current])
   if ms>=31000:break
   time.sleep(.38)
  rc=[j.result() for j in jobs]
 omit=[int(not present(p)) for p in files]
 short=[[sum('runners/' in p for (p,) in d.execute('select path from test_file_keys')),present(test)]]
 report=dict(version=version,case=case,trial=trial,sig=sig,rc=rc,gaps=[round((b-a)*1000) for a,b in zip(times,times[1:])],initial=rows,minimum=minimum,listed_min=listed_min,final=total,obs=observations,missing=omit,subset=short,status=s,details=details())
 print('CONTROL',json.dumps(report));assert rc==[0]*len(files)
 assert total==rows==minimum and rev and not any(omit)
 if total<rows and version==254 and case in ('early','late','elevenMixed','threeSlow'):
  other=Path('packages/cezar/src/detached-process.ts')
  sources=[named(source),named(other)]
  kind=['edit','session','wait','restart'][trial%4]
  last=stats()[0];t=clock()
  if kind=='edit':
   with test.open('ab') as f:f.write(b'\n// another change\n')
   answer=dohook(test)
  if kind=='session':
   new_session=str(uuid.uuid4());answer=run(*hook,input=json.dumps(dict(session_id=new_session,transcript_path='/dev/null',cwd=str(path),hook_event_name='SessionStart',source='startup')).encode())
  if kind=='wait':answer=named(test,True)
  if kind=='restart':
   d.close();answer=[run(*cli,'stop',timeout=120),run(*cli,'start',timeout=150),run(*hook,input=payload)];d=db()
  hist=[]
  while True:
   time.sleep(.5);a=status();count=stats()[0];snap=[count,a['listed'],a['part'],a['rev']];ms=round(1000*(clock()-t))
   if not hist or hist[-1][1]!=snap:hist.append([ms,snap])
   if ms>=45000 or count>=rows and a['listed'] and not a['part']:break
  print('HEAL',json.dumps(dict(case=case,trial=trial,sources=sources,afterNamed=last,kind=kind,answer=answer,hist=hist,final=count,status=a,restored=bool(present(test)),details=details())))
 d.close()
version,case,chunk,reps=sys.argv[1:];version=int(version);chunk=int(chunk);reps=int(reps)
cli=[root/'beta/bin/squeal']
def hooks(h):return [*cli,'hook','claude-code',h]
print('VERSION',silent(*cli,'--version'))
source=setup('squawk','04c3936bf2e016a70a2df65c26cabc63192b42b8')
for trial in range(chunk,chunk+reps):
 with tempfile.TemporaryDirectory(dir=tmp) as folder:
  path=Path(folder)/'probe';assert run('cp','-a',source,path,timeout=180)==0;os.chdir(path)
  try:measure(path,False)
  finally:
   if Path('.git/squeal').is_dir():print('stop',run(*cli,'stop',timeout=150))
   os.chdir(root)
