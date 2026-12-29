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
   for k in ('write_bytes','cancelled_write_bytes','wchar'):out[tag+'_'+k]=out.get(tag+'_'+k,0)+values[k]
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

def measure(path,name,pair,mode):
 global chosen
 assert run(sq,'start')==0
 payload=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555',transcript_path='/dev/null',cwd=str(path),hook_event_name='SessionStart',source='startup')).encode()
 assert run(sq,'hook','claude-code','session-start',input=payload)==0
 if name=='squawk':print('import',run(sq,'import',tmp/'export.bin',timeout=200))
 for i in range(90):
  time.sleep(2)
  try:
   d=db()
   if d.execute('select count(key) from test_file_keys').fetchone()[0]>500:break
  except sqlite3.Error:pass
 else:raise RuntimeError('listing')
 def stats():
  return d.execute('''select count(*),count(key),count(pending),(select count(*) from results),(select count(*) from known_states where validity='current'),(select max(number) from revisions) from test_file_keys''').fetchone()
 tests=[Path(r[0]) for r in d.execute('select distinct path from test_file_keys where key is not null order by path') if r[0].endswith(('.test.ts','.test.js','.test.mjs','.test.tsx')) and Path(r[0]).is_file() and not Path(r[0]).is_symlink()]
 tests=sorted(tests,key=lambda p:p.stat().st_size)
 if chosen is None:chosen=tests[:14]
 print('matched',len(set(chosen)&set(tests)))
 tests=chosen
 assert len(tests)>13
 print('seed',run(sq,'status','--wait','90000',*tests[10:13],timeout=100))
 for i in range(60):
  time.sleep(1)
  s=stats()
  if s[1]>500 and s[3]>0 and s[2]==0:break
 print('baseline',stats())
 assert stats()[3]>0
 time.sleep(3)
 monitors={k:Wal(Path('.git/squeal/'+k+'.sqlite')) for k in ['store','code','lint']}
 pid,others=holders()
 print('holders',len(others),'io',list(sync_io(pid,others,monitors)))
 for i,p in enumerate(tests[:10]):
  s=stats();low=s[1];old=s[-1] or 0
  published=visible=cpu_pub=ready=None
  start=sync_io(pid,others,monitors);t=clock()
  with p.open('ab') as out:out.write(b'\n// measurement\n')
  while clock()-t<65:
   time.sleep(.009)
   for mon in monitors.values():mon.poll()
   keys,pending,rev,refined=d.execute('''select count(key),count(pending),coalesce((select max(number) from revisions),0),coalesce((select max(cast(value as integer)) from meta where key glob 'refined.*'),0) from test_file_keys''').fetchone()
   low=min(low,keys)
   if rev>old and refined>=rev and published is None:
    published=round((clock()-t)*1000)
   if rev>old and keys>=s[1]-1 and pending==0 and published is not None:
    if ready is None:ready=clock()
    if clock()-ready>1.8:break
   else:ready=None
  end=sync_io(pid,others,monitors); elapsed=round((clock()-t)*1000)
  if ready:visible=round((ready-t)*1000)
  cost={k:end[k]-v for k,v in start.items() if k in end}
  print('DISK',json.dumps(dict(pair=pair,mode=mode,edit=i+1,withdrawn=s[1]-low,published=published,visible=visible,window=elapsed,after=stats(),**cost)))
  if not published or rev!=old+1:print('warning',published,rev,old)
 print('PAGES',json.dumps(dict(pair=pair,mode=mode,**{k:m.finish() for k,m in monitors.items()})))
 d.close()
errors=0
pair=int(sys.argv[1]);chosen=None
native=sq;stable=root/'stable/plugins/claude-code/dist/cli/squeal.mjs'
assert '0.1.812' in silent(stable,'--version')
name='squawk';source=setup(name,'04c3936bf2e016a70a2df65c26cabc63192b42b8')
for mode in [[0,1,2],[2,0,1],[1,2,0]][pair-1]:
 sq=stable if mode==2 else native
 print('arm',name,pair,mode)
 with tempfile.TemporaryDirectory(dir=tmp) as td:
  path=Path(td)/['unchanged-base','unproved-upper-bound','stable-arm'][mode]
  assert run('cp','-a',source,path)==0
  os.chdir(path)
  try:measure(path,name,pair,mode)
  except Exception as e:
   tb=sys.exc_info()[2]
   while tb.tb_next:tb=tb.tb_next
   print('error',type(e).__name__,tb.tb_lineno);errors+=1
  finally:
   if Path('.git/squeal').is_dir():print('stop',run(sq,'stop',timeout=45))
   os.chdir(root)
sys.exit(int(errors>0))
