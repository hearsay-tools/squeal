import json,sqlite3,os,subprocess as sp,time,sys,collections,tempfile
from pathlib import Path
root=Path.cwd()
dist=root/'stable/plugins/claude-code/dist'
cli=['node',dist/'cli/squeal.mjs']
def hookcmd(h):return ['node',dist/(h+'.mjs')]
# Instrument the same SQLite counters stable uses for long writes, without changing transaction handling.
import re
for f in ['squeal','store-relay','store-writer']:
 p=dist/'cli'/(f+'.mjs');t=p.read_text();i=t.index('function startWrite(db)');j=t.index('function longWriteLine',i);a=t[i:j];tag=re.search(r'database: (basename\d*\(fileOf\d*\(db\)\))',a)[1];z=a.replace('  return function endWrite() {',f'''  const m = {tag} === 'store.sqlite';
  const start = m ? probeBytes() : 0;
  return function endWrite() {{
    const n = totalChanges(db) - changes;
    if(m && n>0) probeLog('TX main '+n+' '+(probeBytes()-start));''');helpers="""import {appendFileSync as probeAppend, readFileSync as probeRead} from 'node:fs';
function probeBytes(){return Number(probeRead('/proc/thread-self/io','utf8').match(/wchar: ([0-9]+)/)[1])}
function probeLog(x){probeAppend("""+json.dumps(os.environ['PROBE_LOG'])+""",x+'\\n')}
""";p.write_text(t[:i]+helpers+z+t[j:]);sp.run(['node','--check',p],check=True)
log=Path(os.environ['PROBE_LOG'])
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
 hook=hookcmd('session-start')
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
 print('initial',len(tests),flush=True)
 import random,concurrent.futures
 assert len(tests)>155
 def hookedit(p):
  call=dict(tool_name='Edit',tool_input=dict(file_path=str(p.absolute())),tool_response=dict(success=True))
  body=json.dumps(dict(session_id=session,transcript_path='/dev/null',cwd=str(path),hook_event_name='PostToolBatch',tool_calls=[call])).encode()
  return run(*hookcmd('post-tool-batch'),input=body,timeout=15)
 pool=concurrent.futures.ThreadPoolExecutor(5)
 tracked=[Path(p) for p in silent('git','ls-files').splitlines() if p.endswith(('.test.ts','.test.js','.test.mjs','.test.tsx')) and Path(p).is_file() and not Path(p).is_symlink()]
 tests=sorted(tracked,key=lambda p:(p.stat().st_size,str(p)))
 for i in range(offset,pair*10):
  randoms=random.Random(115100+i)
  count=2+i%4
  gaps=[randoms.randint(50,500) for _ in range(count-1)]
  if i%5==0:gaps=[50]*(count-1)
  if i%5==1:gaps=[500]*(count-1)
  files=tests[i*4:i*4+count] if count<5 else tests[120+(i//4)*5:125+(i//4)*5]
  digest=hashlib.sha256(b'\0'.join(os.fsencode(p) for p in files)).hexdigest()[:16]
  s=stats();low=s[1];old=s[-1] or 0;assert s[0]==2622 and s[1]>2000
  live=stats()[4]
  def holders():
   t={};main=str(path/'.git/squeal/store.sqlite')
   for p in Path('/proc').glob('[0-9]*'):
    if int(p.name)==os.getpid():continue
    try:
     if any(os.readlink(f)==main for f in (p/'fd').iterdir()): t[int(p.name)]=int(re.search('wchar: ([0-9]+)',(p/'io').read_text())[1])
    except (OSError,ValueError):pass
   return t
  startIO=holders()
  pos=log.stat().st_size;t=clock();ready=None
  jobs=[];times=[]
  for j,p in enumerate(files):
   if j:time.sleep(max(0,times[-1]+gaps[j-1]/1000-clock()))
   with p.open('ab') as out:out.write(b'\n// measurement burst\n')
   times.append(clock());jobs.append(pool.submit(hookedit,p))
  saved=times[-1]
  while clock()-saved<65:
   time.sleep(.15)
   keys,pending,rev,refined=d.execute('''select count(key),count(pending),coalesce((select max(number) from revisions),0),coalesce((select max(cast(value as integer)) from meta where key glob 'refined.*'),0) from test_file_keys''').fetchone()
   low=min(low,keys)
   if rev>old and refined>=rev and keys>=s[1]-1 and pending==0:
    if ready is None:ready=clock()
    if clock()-ready>2:break
   else:ready=None
  hooks=[j.result() for j in jobs]
  tx=collections.Counter();cost=collections.Counter();lines=[]
  for l in log.read_text()[pos:].splitlines():
   if l.startswith('TX '):
    kind,rows,us=l[3:].rsplit(' ',2);tx[kind]+=int(rows);cost[kind]+=int(us)
   else:lines.append(l)
  afterIO=holders();wchar={k:v-startIO[k] for k,v in afterIO.items() if k in startIO}
  detail=dict(beforeCurrent=live,wchar=wchar,digest=digest,after=keys,settled=bool(ready),ms=round(1000*(clock()-t)),lines=lines,tx=tx,threadWchar=sum(cost.values()),actual=[round((b-a)*1000) for a,b in zip(times,times[1:])],rc=hooks,rev=rev,old=old,refined=refined,pending=pending,stats=stats(),byphase=d.execute('select pending,count(*),count(key) from test_file_keys group by pending').fetchall())
  print('BURST',json.dumps(dict(arm=mode,i=i,n=count,gaps=gaps,low=low,s=s[1],**detail)))
  assert all(r==0 for r in hooks)
  if not ready or stats()[0]!=s[0]:break
 pool.shutdown();d.close();return i+1
pair,mode=map(int,sys.argv[1:]);name='squawk'

log.touch()
source=setup(name,'04c3936bf2e016a70a2df65c26cabc63192b42b8')
offset=(pair-1)*10;probe=False
while offset<pair*10:
 print('arm',pair,mode,int(probe))
 path=Path(tempfile.mkdtemp(dir=tmp))/['unchanged-base','settings','proof','meta'][mode]
 assert run('cp','-a',source,path,timeout=180)==0
 os.chdir(path)
 try:offset=measure(path,probe)
 except Exception as e:
  tb=sys.exc_info()[2]
  while tb.tb_next:tb=tb.tb_next
  print('error',type(e).__name__,tb.tb_lineno);sys.exit(1)
 finally:
  if Path('.git/squeal').is_dir():
   try:rc=run(*cli,'stop',timeout=150)
   except sp.TimeoutExpired:rc=124
   print('stop',rc)
   print([row for row in log.read_text().splitlines() if row.startswith('SHRINK')][:5])
   if probe and rc:sys.exit(1)
  os.chdir(root)
