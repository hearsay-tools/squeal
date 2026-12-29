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

def sample(pid):
 # /proc/stat counts reaped children. Include descendants that are still live.
 stat={};children=collections.defaultdict(list)
 for f in Path('/proc').glob('[0-9]*/stat'):
  try:
   v=f.read_text().rsplit(')',1)[1].split();p=int(f.parent.name)
   stat[p]=(int(v[1]),sum(map(int,v[11:13])),sum(map(int,v[13:15])))
   children[int(v[1])].append(p)
  except (OSError,ValueError,UnicodeError):pass
 def ticks(p):return stat[p][1]+stat[p][2]+sum(ticks(c) for c in children[p])
 out=dict(daemon=stat[pid][1]*1000/hz,tree=ticks(pid)*1000/hz,writer=0,main=0,writes=0,bytes=0)
 for task in Path('/proc',str(pid),'task').iterdir():
  try:
   n=(task/'comm').read_text().strip()
   if not n.startswith('writer-'):continue
   tm=int((task/'schedstat').read_text().split()[0])/1e6
   out['writer']+=tm
   if n.startswith('writer-store'):
    out['main']+=tm
    io=dict(x.split(': ') for x in (task/'io').read_text().splitlines())
    out['writes']+=int(io['syscw']);out['bytes']+=int(io['wchar'])
  except OSError:pass
 return out

def measure(path,name,pair,mode):
 off=log.stat().st_size if log.exists() else 0
 assert run(sq,'start')==0
 payload=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555',transcript_path='/dev/null',cwd=str(path),hook_event_name='SessionStart',source='startup')).encode()
 assert run(sq,'hook','claude-code','session-start',input=payload)==0
 if name=='squawk':assert run(sq,'import',tmp/'export.bin')==0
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
 assert len(tests)>13
 print('seed',run(sq,'status','--wait','90000',*tests[10:13],timeout=100))
 for i in range(60):
  time.sleep(1)
  s=stats()
  if s[1]>500 and s[3]>0 and s[2]==0:break
 print('baseline',stats())
 assert stats()[3]>0
 time.sleep(3)
 pid=collections.Counter(int(line.split()[0]) for line in log.read_text()[off:].splitlines()).most_common(1)[0][0]
 print('writer_count',sum(1 for f in Path('/proc',str(pid),'task').glob('*/comm') if f.read_text().startswith('writer-')))
 for i,p in enumerate(tests[:10]):
  s=stats();low=s[1];old=s[-1] or 0
  published=visible=cpu_pub=ready=None
  off=log.stat().st_size;start=sample(pid);t=clock()
  with p.open('ab') as out:out.write(b'\n// measurement\n')
  while clock()-t<65:
   time.sleep(.015 if published is None else .08)
   keys,pending,rev,refined=d.execute('''select count(key),count(pending),coalesce((select max(number) from revisions),0),coalesce((select max(cast(value as integer)) from meta where key glob 'refined.*'),0) from test_file_keys''').fetchone()
   low=min(low,keys)
   if rev>old and refined>=rev and published is None:
    published=round((clock()-t)*1000);cpu_pub=sample(pid)
   if rev>old and keys>=s[1]-1 and pending==0 and published is not None:
    if ready is None:ready=clock()
    if clock()-ready>1.8:break
   else:ready=None
  end=sample(pid); elapsed=round((clock()-t)*1000)
  if ready:visible=round((ready-t)*1000)
  raw=log.read_bytes()[off:].splitlines(keepends=True)
  tx=[(int(l.split()[1]),int(l.split()[2]),len(l)) for l in raw if int(l.split()[0])==pid]
  def delta(data):
   return {k:round(data[k]-v,3) for k,v in start.items()}
  cost=delta(end);cost['writes']-=sum(a for a,b,n in tx);cost['bytes']-=sum(n*a for a,b,n in tx)
  print('RESULT',json.dumps(dict(repo=name,pair=pair,mode=mode,edit=i+1,withdrawn=s[1]-low,tx=len(tx),main_tx=sum(a for a,b,n in tx),rows=sum(b for a,b,n in tx),main_rows=sum(a*b for a,b,n in tx),published=published,visible=visible,window=elapsed,through_pub=delta(cpu_pub) if cpu_pub else None,after=stats(),**cost)))
  assert published and visible and rev==old+1
 d.close()
errors=0
for name,sha in [('squawk','04c3936bf2e016a70a2df65c26cabc63192b42b8'),('squeal','f76c0b7563bea14a9287e96caa15ca6b89fd16a2')]:
 print('project',name)
 source=setup(name,sha)
 for pair in range(1,4):
  for mode in ([0,1] if pair!=2 else [1,0]):
   print('arm',name,pair,mode)
   with tempfile.TemporaryDirectory(dir=tmp) as td:
    path=Path(td)/('unproved-upper-bound' if mode else 'unchanged-base')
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
    if errors>=2:sys.exit(1)
sys.exit(int(errors>0))
