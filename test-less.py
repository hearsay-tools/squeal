import json,sqlite3,os,subprocess as sp,time,sys,collections,tempfile
from pathlib import Path
root=Path.cwd()
sq=root/'rust/target/release/squeal'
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

import struct
class Wal:
 # Read the wal-index page-number arrays. No checkpoint request or WAL lock.
 def __init__(self,path):
  self.path=path
  self.shm=Path(str(path)+'-shm')
  self.salt=None;self.pages=[];self.back=0;self.size=4096
  self.before=self.catalog()
  self.wal=collections.Counter();self.ck=collections.Counter();self.poll();self.wal.clear();self.ck.clear()
 def catalog(self):
  if not self.path.exists():return {}
  try:
   c=sqlite3.connect('file:'+str(self.path)+'?mode=ro',uri=True,timeout=2)
   self.size=c.execute('pragma page_size').fetchone()[0]
   tables=dict(c.execute('select name,tbl_name from sqlite_schema'))
   rows={pg:tables.get(key,key) for key,pg in c.execute('select name,pageno from dbstat')}
   c.close();return rows
  except sqlite3.Error as e:print('catalog error',e.sqlite_errorcode);return {}
 def merge(self,end):
  self.ck.update(set(self.pages[self.back:end]));self.back=end
 def poll(self):
  try:data=self.shm.read_bytes()
  except OSError:return
  if len(data)<136 or data[:48]!=data[48:96] or not data[12]:return
  mx=struct.unpack_from('<I',data,16)[0];back=struct.unpack_from('<I',data,96)[0]
  if mx>len(data)//8 or back>mx:return
  salt=data[32:40]
  if salt!=self.salt or mx<len(self.pages):
   self.merge(len(self.pages));self.back=0;self.pages=[];self.salt=salt
  while len(self.pages)<mx:
   block,within=divmod(len(self.pages)+34,4096);count=min(mx-len(self.pages),4096-within)
   if block*32768+(within+count)*4>len(data):return
   batch=struct.unpack_from('<%dI'%count,data,block*32768+within*4)
   self.pages.extend(batch);self.wal.update(batch)
  if back>self.back:self.merge(back)
 def samples(self):return sum(self.wal.values())*(24+self.size),sum(self.ck.values())*self.size
 def finish(self):
  after=self.catalog()
  def tags(hist):
   t=collections.Counter()
   for pg,n in hist.items():
    a=self.before.get(pg);b=after.get(pg)
    t['moved' if a and b and a!=b else a or b or 'unmapped']+=n
   return dict(t.most_common(15))
  return dict(size=self.size,before=len(self.before),after=len(after),frames=sum(self.wal.values()),checkpoint=sum(self.ck.values()),wal=tags(self.wal),ck=tags(self.ck))
def holders():
 main=[];others=set();lock=[];folder=str(Path.cwd()/'.git/squeal')+'/'
 for proc in Path('/proc').glob('[0-9]*'):
  pid=int(proc.name)
  if pid==os.getpid():continue
  try:
   for fd in (proc/'fd').iterdir():
    try:name=os.readlink(fd)
    except OSError:continue
    if name.startswith(folder+'locks/'):lock.append(pid)
    if name==folder+'store.sqlite':main.append(pid)
    if name in [folder+'code.sqlite',folder+'lint.sqlite']:others.add(pid)
  except OSError:pass
 pid=collections.Counter(lock or main).most_common(1)[0][0]
 return pid,others-{pid}
def sync_io(pid,others,monitors):
 out={}
 def io(tag,proc):
  try:
   values={k:int(v) for k,v in [line.split(': ') for line in (proc/'io').read_text().splitlines()]}
   for k in ('syscw','wchar','syscr','rchar'):out[tag+'_'+k]=out.get(tag+'_'+k,0)+values[k]
   out[tag+'_cpu']=out.get(tag+'_cpu',0)+int((proc/'schedstat').read_text().split()[0])//1000
  except OSError:pass
 proc=Path('/proc',str(pid));io('daemon',proc)
 for task in (proc/'task').iterdir():
  try:n=(task/'comm').read_text().strip()
  except OSError:continue
  if n.startswith('writer-'):io(n[7:].split('.')[0],task)
 for other in others:io('extra',Path('/proc',str(other)))
 for k,mon in monitors.items():
  mon.poll();out[k+'_wal'],out[k+'_ck']=mon.samples()
 return out


def measure(path,probe):
 import uuid,hashlib
 session=str(uuid.uuid4())
 print('start',run(sq,'start',timeout=150))
 payload=json.dumps(dict(session_id=session,transcript_path='/dev/null',cwd=str(path),hook_event_name='SessionStart',source='startup')).encode()
 hook=[sq,'hook','claude-code','session-start']
 rc=run(*hook,input=payload)
 print('hook',rc);assert rc==0
 d=db()
 for _ in range(60):
  if d.execute('select 1 from consumers where session_id=?',(session,)).fetchone():break
  time.sleep(.25)
 else:raise RuntimeError('registration')
 print('registered',1)
 rc=run(sq,'import',tmp/'export.bin',timeout=240);print('import',rc);assert rc==0
 def stats():
  return d.execute('''select count(*),count(key),count(pending),(select count(*) from results),(select count(*) from known_states where validity='current'),(select max(number) from revisions) from test_file_keys''').fetchone()
 for _ in range(150):
  time.sleep(2);s=stats()
  if s[1]>2000 and s[3]>40000:break
 else:print('listing failed',s);raise RuntimeError('listing')
 tests=[Path(r[0]) for r in d.execute('select distinct path from test_file_keys where key is not null order by path') if r[0].endswith(('.test.ts','.test.js','.test.mjs','.test.tsx')) and Path(r[0]).is_file() and not Path(r[0]).is_symlink()]
 tests=sorted(tests,key=lambda p:p.stat().st_size)
 assert len(tests)>13
 print('seed',run(sq,'status','--wait','90000',*tests[10:13],timeout=115))
 for _ in range(90):
  time.sleep(1);s=stats()
  if s[1]>2000 and s[3]>40000 and s[2]==0:break
 print('baseline',stats());time.sleep(3)
 # A digest, not paths, to check that the nine jobs cover identical edits.
 signature=hashlib.sha256(b'\0'.join(os.fsencode(p) for p in tests[:10])).hexdigest()
 if not probe:print('selection',signature)
 monitors={} if probe else {k:Wal(Path('.git/squeal/'+k+'.sqlite')) for k in ['store','code','lint']}
 pid,others=holders()
 for i,p in enumerate(tests[:1 if probe else 10]):
  s=stats();low=s[1];old=s[-1] or 0
  published=visible=ready=None;result=0
  temp_max=0; pos=log.stat().st_size;start=sync_io(pid,others,monitors);t=clock()
  with p.open('ab') as out:out.write(b'\n// measurement\n')
  while clock()-t<150:
   time.sleep(.012)
   for mon in monitors.values():mon.poll()
   now=0
   for fd in Path('/proc',str(pid),'fd').iterdir():
    try:
     if 'etilqs_' in os.readlink(fd):now+=1
    except OSError:pass
   temp_max=max(temp_max,now)
   keys,pending,rev,refined=d.execute('''select count(key),count(pending),coalesce((select max(number) from revisions),0),coalesce((select max(cast(value as integer)) from meta where key glob 'refined.*'),0) from test_file_keys''').fetchone()
   low=min(low,keys)
   if rev>old and refined>=rev and published is None:published=round((clock()-t)*1000)
   if rev>old and not result:
    result=d.execute('''select count(*) from checks c join results r on r.check_id=c.id join test_file_keys k on k.path=c.test_path and k.project=c.project and k.key=r.key and k.worktree_id=r.worktree_id where c.test_path=? and r.revision>?''',(str(p),old)).fetchone()[0]
   if result and rev>old and keys>=s[1]-1 and pending==0 and published is not None:
    if ready is None:ready=clock()
    if clock()-ready>1.8:break
   else:ready=None
  end=sync_io(pid,others,monitors);elapsed=round((clock()-t)*1000)
  if ready:visible=round((ready-t)*1000)
  cost={k:end[k]-v for k,v in start.items() if k in end}
  print('SMOKE' if probe else 'DISK',json.dumps(dict(pair=pair,mode=mode,edit=i+1,temp=temp_max,withdrawn=s[1]-low,published=published,visible=visible,window=elapsed,after=stats(),results=result,**cost)))
  print(log.read_text()[pos:]);
  assert result and published;
  if probe:assert result and rev>old
  if not published or rev!=old+1 or not result:print('warning',published,rev,old,result)
 if not probe:print('PAGES',json.dumps(dict(pair=pair,mode=mode,**{k:m.finish() for k,m in monitors.items()})))
 print('META',d.execute("select count(*),sum(length(value)),max(length(value)),sum(case when key like '%exact%' then length(value) else 0 end) from meta").fetchone())
 wt=d.execute('select worktree_id from test_file_keys limit 1').fetchone()[0]
 def rows():
  return dict(d.execute('select worktree_id,count(key) from test_file_keys group by worktree_id'))
 def event(name,act,delay):
  before=rows(); low=before.copy(); pos=log.stat().st_size
  t=clock(); assert act()==0
  while clock()-t<delay:
   for k,v in rows().items():low[k]=min(low.get(k,v),v)
   time.sleep(.025)
  after=rows(); print('EVENT',name,[('main' if k==wt else 'peer',v,low[k],after.get(k,0)) for k,v in before.items()]);print(log.read_text()[pos:])
 def git(*args):return run('git','-c','user.name=probe','-c','user.email=probe@example.invalid',*args)
 event('commit',lambda:git('commit','-qam','ten edits'),13)
 assert git('branch','prior')==0
 assert git('commit','--allow-empty','-qm','same tree')==0
 time.sleep(8)
 event('equal-switch',lambda:git('switch','--quiet','prior'),13)
 peer=path.parent/'peer'
 assert git('worktree','add','--detach',peer,'HEAD')==0
 assert run('pnpm','install','--frozen-lockfile',cwd=peer,timeout=200)==0
 session=str(uuid.uuid4())
 payload=json.dumps(dict(session_id=session,transcript_path='/dev/null',cwd=str(peer),hook_event_name='SessionStart',source='startup')).encode()
 assert run(sq,'start',cwd=peer,timeout=150)==0
 assert run(*hook,input=payload,cwd=peer,timeout=150)==0
 for _ in range(120):
  time.sleep(2)
  if len(rows())==2 and min(rows().values())>2000 and stats()[2]==0:break
 print('PEER',list(rows().values()));assert len(rows())==2 and min(rows().values())>2000
 time.sleep(5)
 def edit():
  with (peer/tests[10]).open('ab') as out:out.write(b'\n// peer\n')
  return 0
 event('peer-edit',edit,40)
 d.close()

pair,mode=map(int,sys.argv[1:]);name='squawk'
if mode>=1:Path(str(log)+'.set').touch()
if mode>=2:Path(str(log)+'.proof').touch()
log.touch()
source=setup(name,'04c3936bf2e016a70a2df65c26cabc63192b42b8')
for probe in (False,):
 print('arm',pair,mode,int(probe))
 path=Path(tempfile.mkdtemp(dir=tmp))/['unchanged-base','settings','proof'][mode]
 assert run('cp','-a',source,path,timeout=180)==0
 os.chdir(path)
 try:measure(path,probe)
 except Exception as e:
  tb=sys.exc_info()[2]
  while tb.tb_next:tb=tb.tb_next
  print('error',type(e).__name__,tb.tb_lineno);sys.exit(1)
 finally:
  if Path('.git/squeal').is_dir():
   try:rc=run(sq,'stop',timeout=150)
   except sp.TimeoutExpired:rc=124
   print('stop',rc)
   print([row for row in log.read_text().splitlines() if row.startswith('SHRINK')][:5])
   if probe and rc:sys.exit(1)
  os.chdir(root)
