import json,sqlite3,pathlib,os,subprocess as sp,time,sys,collections
from pathlib import Path
root=Path.cwd()
sq=root/'rust/target/release/squeal'
log=Path(os.environ['PROBE_LOG'])
def run(*a,timeout=120,**kwargs):
 try:return sp.run(a,timeout=timeout,stdout=sp.DEVNULL,stderr=sp.DEVNULL,**kwargs).returncode
 except sp.TimeoutExpired:return 124
def silent(*a):return sp.check_output(a,stderr=sp.DEVNULL,timeout=60).decode().strip()
def db():
 d=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True,timeout=2)
 d.execute('pragma query_only=ON')
 return d
def probe(name,sha):
 path=Path(os.environ['RUNNER_TEMP'])/name
 path.mkdir();os.chdir(path)
 assert run('git','init','-q')==0
 assert run('git','remote','add','origin',f'https://github.com/hearsay-tools/{name}.git')==0
 assert run('git','fetch','--depth','50','origin',sha)==0
 assert run('git','checkout','--detach',sha)==0
 assert Path('squeal.config.json').is_file()
 ver=json.loads(Path('package.json').read_text())['packageManager'].split('+')[0]
 print('install',run('npm','install','-g',ver))
 assert run('pnpm','install','--frozen-lockfile',timeout=200)==0
 print('start',run(sq,'start'))
 payload=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555',transcript_path='/dev/null',cwd=str(path),hook_event_name='SessionStart',source='startup')).encode()
 print('hook',run(sq,'hook','claude-code','session-start',input=payload))
 ref='refs/squeal/'+sha
 if name=='squawk' and run('git','fetch','--depth','1','origin',ref)==0:
  f=silent('git','ls-tree','-r','--name-only','FETCH_HEAD').splitlines()[0]
  artifact=path.parent/'export.bin'
  with artifact.open('wb') as out:sp.run(['git','cat-file','blob','FETCH_HEAD:'+f],stdout=out,stderr=sp.DEVNULL,check=True,timeout=60)
  print('import',run(sq,'import',artifact))
 for i in range(90):
  time.sleep(2)
  try:
   d=db()
   if d.execute('select count(key) from test_file_keys').fetchone()[0]>500:break
  except sqlite3.Error:pass
 else:raise RuntimeError('listing')
 def stats():
  return d.execute('select count(*),count(key),count(pending),(select count(*) from results),(select count(*) from known_states where validity="current"),(select max(number) from revisions) from test_file_keys'.replace('"current"',"'current'")).fetchone()
 print('listed',stats())
 tests=[Path(r[0]) for r in d.execute('select distinct path from test_file_keys where key is not null order by path') if r[0].endswith(('.test.ts','.test.js','.test.mjs','.test.tsx')) and Path(r[0]).is_file() and not Path(r[0]).is_symlink()]
 tests=sorted(tests,key=lambda p:p.stat().st_size)
 print('eligible',len(tests))
 if len(tests)<11:raise RuntimeError('test_count')
 seed=tests[10:13]
 print('seed',run(sq,'status','--wait','90000',*seed,timeout=100))
 for i in range(60):
  time.sleep(1)
  s=stats()
  if s[1]>500 and s[3]>0 and s[2]==0:break
 print('baseline',stats())
 if stats()[3]==0:raise RuntimeError('empty_results')
 time.sleep(3)
 for i,p in enumerate(tests[:10]):
  off=log.stat().st_size if log.exists() else 0
  s=stats(); low=s[1]
  with p.open('ab') as out:out.write(b'\n// measurement\n')
  t=time.monotonic();ready=None
  while time.monotonic()-t<65:
   time.sleep(.1)
   counts=stats();low=min(low,counts[1])
   if (counts[-1] or 0)>(s[-1] or 0) and counts[1]>=s[1]-1 and counts[2]==0:
    if ready is None:ready=time.monotonic()
    if time.monotonic()-ready>2:break
   else: ready=None
  print('edit',i+1,'low',low,'end',stats())
  if log.exists():
   for line in log.read_text()[off:].splitlines():
    kind,vals=line.split(' ',1)
    if kind in ['engine','writer']:
     fields=json.loads(vals)
     if all(isinstance(v,int) for v in fields.values()) and all(k.replace('_','').isalpha() for k in fields):print(kind,json.dumps(fields,sort_keys=True))
for name,sha in [('squawk','04c3936bf2e016a70a2df65c26cabc63192b42b8'),('squeal','f76c0b7563bea14a9287e96caa15ca6b89fd16a2')]:
 print('project',name)
 try:probe(name,sha)
 except Exception as e:
  tb=sys.exc_info()[2]
  while tb.tb_next:tb=tb.tb_next
  print('error',type(e).__name__,tb.tb_lineno)
 finally:
  if Path('.git/squeal').is_dir():print('stop',run(sq,'stop',timeout=30))
