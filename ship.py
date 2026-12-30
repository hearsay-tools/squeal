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
 def series(i,trial):
  n=2+i%4;files=tests[i*4:i*4+n] if n<5 else tests[120+(i//4)*5:125+(i//4)*5]
  gaps={0:[50],1:[500,500],2:[312,353,202],3:[311,238,435,356],10:[50]*3,11:[500]*4}[i]
  sig=hashlib.sha256(b'\0'.join(os.fsencode(p) for p in files)).hexdigest()[:16]
  def keys():return [d.execute('select key from test_file_keys where path=? and key is not null',(str(p),)).fetchone() for p in files]
  old=stats()[-1] or 0;before=keys();times=[];jobs=[]
  for j,p in enumerate(files):
   if j:time.sleep(max(0,times[-1]+gaps[j-1]/1000-clock()))
   with p.open('ab') as out:out.write(b'\n// measurement burst\n')
   times.append(clock());jobs.append(pool.submit(dohook,p))
  saved=times[-1];delta=lambda:round(1000*(clock()-saved));observations=[];over=None;first=None;ready=None;allfiles=None;strong=None
  while True:
   s=status();ms=delta();total,live,pend,_,_,rev=stats();changed=sum(y is not None and x!=y for x,y in zip(before,keys()));points=score(s)
   current=[live,pend,rev,changed,points,s['n']['unknown'],s['ph'].get('queued',0),s['ph'].get('running',0),s['listed'],s['part']]
   if not observations or observations[-1][1]!=current:observations.append([ms,current])
   covered=(rev or 0)>old and s['rev']==rev and s['listed'] and live>=target and changed==n
   if covered and points>=base and first==None:first=ms
   if covered and points>=target and strong==None:strong=ms
   if covered and points==total and allfiles==None:allfiles=ms
   if covered and points>=base and pend==0:
    if ready==None:ready=ms
    if ms-ready>=1500:break
   else:ready=None
   if ms>=30000 and over is None:
    over=dict(t=ms,status=s,details=details());print('AT30',version,case,chunk,i,trial,json.dumps(over))
   if ms>=44000:break
   time.sleep(.28)
  rc=[j.result() for j in jobs]
  print('ANSWER',json.dumps(dict(version=version,case=case,chunk=chunk,i=i,trial=trial,sig=sig,old=old,gaps=[round((b-a)*1000) for a,b in zip(times,times[1:])],rc=rc,base=base,target=target,allfiles=allfiles,strong=strong,first=first,ready=ready,obs=observations,final=s,details=details())))
  assert rc==[0]*n
  return ready!=None
 with concurrent.futures.ThreadPoolExecutor(5) as pool:
  if offset==0:
   for i in ([0,1,2] if case==3 else [10]):
    if not series(i,-1):break
  for trial in range(offset,5):
   if not series(case,trial):return trial+1
 return 5
version,case,chunk=sys.argv[1:];case=int(case);chunk=int(chunk)
dist=root/'stable/plugins/claude-code/dist'
cli=['node',dist/'cli/squeal.mjs'] if version=='stable' else [root/'beta/bin/squeal']
def hooks(h):return ['node',dist/(h+'.mjs')] if version=='stable' else [*cli,'hook','claude-code',h]
print('VERSION',silent(*cli,'--version'))
source=setup('squawk','04c3936bf2e016a70a2df65c26cabc63192b42b8')
offset=0
while offset<5:
 with tempfile.TemporaryDirectory(dir=tmp) as folder:
  path=Path(folder)/'probe';assert run('cp','-a',source,path,timeout=180)==0;os.chdir(path)
  try:offset=measure(path,False)
  finally:
   if Path('.git/squeal').is_dir():print('stop',run(*cli,'stop',timeout=150))
   os.chdir(root)
