import os,sys,time,sqlite3,statistics,json,subprocess as sp,collections,tempfile,shutil,contextlib,traceback
from pathlib import Path
T=Path(os.environ['TMPDIR']);source=Path.cwd();tag='ace84ed8f3eb094a23aca0bf28fb20aa36366dfe'; head='e755c30cbe985332a8cb6636acaf0abedb1891f2'
name='test/policy/checks-description.test.ts';clock=time.monotonic

def one(arm):
 home=Path(tempfile.mkdtemp(dir=T));r=home/'r';td=home/'tmp';td.mkdir();logs=home/'git.log';logs.touch();stderr=home/'log'
 sp.run(['git','clone','-q','--shared',str(source),str(r)],check=True);sp.run(['git','checkout','-q','--detach',head],cwd=r,check=True)
 sp.run(['pnpm','install','--frozen-lockfile'],cwd=r,check=True,stdout=sp.DEVNULL)
 shutil.copy(T/'timed',home/'git'); env=dict(PATH=str(home)+':'+os.path.dirname(shutil.which('node'))+':/usr/bin:/bin',HOME=str(home),TMPDIR=str(td),XDG_RUNTIME_DIR=str(home),LANG='C.UTF-8',GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',TIMED_LOG=str(logs),SQUEAL_RUNNER_HOST=str(r/'plugins/claude-code/dist/cli/squeal.mjs'))
 args=[str(T/arm)]
 if arm=='stable':
  stable=home/'stable';stable.mkdir()
  tar=sp.check_output(['git','archive',tag,'plugins/claude-code','package.json']);sp.run(['tar','xf','-'],cwd=stable,input=tar,check=True)
  (stable/'node_modules').symlink_to(r/'node_modules');args=['node',str(stable/'plugins/claude-code/dist/cli/squeal.mjs')];del env['SQUEAL_RUNNER_HOST']
 print('arm',arm,sp.check_output(args+['--version'],cwd=r,env=env,text=True).strip(),flush=True)
 target=r/name; db=r/'.git/squeal/store.sqlite';time.sleep(2);sp.run(['git','status','--porcelain'],cwd=r,check=True,stdout=sp.DEVNULL)
 with stderr.open('w') as f:p=sp.Popen([*args,'daemon',str(r)],cwd=r,env=env,stdout=f,stderr=f)
 def cpu():
  assert p.poll()==None,(p.returncode,stderr.read_text()[-700:]);return sum(map(int,Path(f'/proc/{p.pid}/stat').read_text().rsplit(')',1)[1].split()[11:13]))/os.sysconf('SC_CLK_TCK')
 def sql(query):
  if db.exists():
   with contextlib.suppress(sqlite3.Error),contextlib.closing(sqlite3.connect(f'file:{db}?mode=ro',uri=True,timeout=2)) as conn:return conn.execute(query).fetchall()
  return []
 def counters(a,b):
  c=collections.Counter();cost=collections.Counter()
  for line in logs.read_text().splitlines():
   w=line.split()
   if len(w)<11 or not a[0]<=float(w[3])<b[0]:continue
   v=next((x for x in w[10:] if not x.startswith('-')),'?')
   if v=='ls-files' and '--' in w:v='ls-files-limited'
   c[v]+=1;cost[v]+=float(w[5])
  return dict(seconds=round(b[0]-a[0],2),calls=c,git=round(sum(cost.values()),3),cpu=round(b[1]-a[1],3),by={k:round(v,3) for k,v in cost.items()})
 try:
  start=clock();num=0
  while clock()-start<250:
   cpu();row=sql('select count(key),count(*) from test_file_keys')
   if row and row[0][0]>2000 and row[0][0]>=.97*row[0][1]:num=row[0][0];break
   time.sleep(2)
  if not num:raise RuntimeError(('startup',row,stderr.read_text()[-1000:]))
  print('READY',arm,num,clock()-start,flush=True)
  time.sleep(20); a=(time.time(),cpu()); time.sleep(60); b=(time.time(),cpu());print('IDLE',arm,counters(a,b),flush=True)
  edits=[];endkeys=[];ts=clock()
  def snapshot():
   row=sql(f"select key from test_file_keys where path='{name}'")
   endkeys.append(row[0][0] if row else None)
  for i in range(20):
   time.sleep(max(0,ts+i*10-clock()))
   if i:snapshot()
   with target.open('a') as f:f.write(f'\n// measurement {i}\n')
   edits.append(int(time.time()*1000))
  time.sleep(max(0,ts+210-clock())); c=(time.time(),cpu()); active=counters(b,c);snapshot()
  result=sql(f"select distinct r.key,r.recorded_at,r.outcome from results r join checks c on r.check_id=c.id where c.test_path='{name}' order by 2")
  ms=[min([t-e for k,t,o in result if e<=t<bound and k==key],default=None) for e,bound,key in zip(edits,edits[1:]+[int(c[0]*1000)],endkeys)]
  print('COST',json.dumps(dict(arm=arm,idle=counters(a,b),active=active,ms=ms,distinctKeys=len(set(endkeys)),states=collections.Counter(o for k,t,o in result),results=len(set(k for k,t,o in result)))),flush=True)
  print('logtail',stderr.read_text()[-500:]); assert active['calls'] and result
 finally:
  sp.run([*args,'stop'],cwd=r,env=env,capture_output=True,timeout=30)
  if p.poll()==None:p.terminate()
  p.wait(timeout=20)
errs=0
for arm in sys.argv[1:]:
 try:one(arm)
 except Exception:traceback.print_exc();errs+=1
assert errs==0
