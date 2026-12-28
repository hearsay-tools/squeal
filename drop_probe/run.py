import concurrent.futures, json, os, random, shutil, signal, sqlite3, subprocess as sp, sys, tempfile, threading, time, traceback
from pathlib import Path
ROOT=Path('/tmp/drop-bins'); HEAD=ROOT/'drop-runtime/squeal'; OLD=ROOT/'drop-beta/bin/squeal'; STABLE=ROOT/'drop-stable/plugins/claude-code/dist/cli/squeal.mjs'
CASE=sys.argv[1]; RNG=random.Random(1108114)
def put(p,s): p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def emit(**x):print(json.dumps(x,sort_keys=True),flush=True)
class F:
 def __init__(self,remote=True,separate=False):
  self.h=Path(tempfile.mkdtemp(prefix='drop-'));self.r=self.h/'repo';self.r.mkdir();self.roots=[self.r];self.bin=OLD;self.seen=self.h/'seen';self.errors=[];self.paths=['a.test.mjs','right.test.mjs','red.test.mjs','test_right.py','test_red.py']
  self.env=dict(HOME=str(self.h),XDG_CONFIG_HOME=str(self.h/'.config'),XDG_RUNTIME_DIR=str(self.h/'runtime'),TMPDIR=str(self.h),PATH='/tmp/pyenv/bin:'+str(self.h)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1')
  (self.h/'runtime').mkdir();self.common=self.h/'metadata' if separate else self.r/'.git'
  init=self.cmd('git','init','-q',*(['--separate-git-dir',str(self.common)] if separate else []));assert init.returncode==0,init.stderr
  for n in ['node_modules','package.json','pnpm-lock.yaml']:
   p=Path('/tmp/v5.0.3')/n
   if p.is_dir():shutil.copytree(p,self.r/n,symlinks=True)
   else:shutil.copy(p,self.r/n)
  put(self.r/'.gitignore','node_modules/\n__pycache__/\n.pytest_cache/\n')
  put(self.r/'data/seed.mjs','good')
  put(self.r/'squeal.config.json',json.dumps({'runner':{'tierSize':4},'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'},'pytest':[{'name':'py','include':['test_*.py'],'python':'/tmp/pyenv/bin/python'}]}))
  put(self.r/'vitest.config.mjs',"export default {test:{include:['*.test.mjs'],setupFiles:['./setup.mjs'],maxWorkers:2}}")
  put(self.r/'setup.mjs',"import fs from 'node:fs'; globalThis.bad=fs.readdirSync('data').some(n=>n.endsWith('.mjs')&&fs.readFileSync('data/'+n,'utf8').includes('bad'));globalThis.observed=Date.now();")
  for name,body in [('a','if(globalThis.bad)throw Error("bad snapshot")'),('right',''),('red','throw Error("unchanged failure")')]:
   put(self.r/(name+'.test.mjs'),"import {it} from 'vitest';import fs from 'node:fs';it('"+name+"',()=>{fs.appendFileSync("+json.dumps(str(self.seen))+",JSON.stringify({name:"+json.dumps(name)+",bad:globalThis.bad,at:globalThis.observed})+'\\n');"+body+"});")
  put(self.r/'test_right.py',"def test_right():\n    assert True\n")
  put(self.r/'test_red.py',"def test_red():\n    assert False, 'unchanged failure'\n")
  self.commit('fixture')
  shutil.copy(Path(__file__).with_name('ssh.py'),self.h/'ssh');(self.h/'ssh').chmod(0o700)
  if remote:self.pool()
 def pool(self):
  put(self.h/'.config/squeal/pools.json',json.dumps({'pools':{'box':{'target':'fake','maxLeases':2,'runners':['vitest','pytest'],'lanes':'all','planning':'remote','whenLost':'not-run','diskCheck':{'enabled':False}}},'repositories':{str(self.roots[0]):{'start':'on-demand','whenFull':'wait','stack':['box']}}}))
 def cmd(self,*args,limit=45):
  env=dict(self.env)
  if args[0]==str(HEAD):env['SQUEAL_RUNNER_HOST']=str(ROOT/'drop-runtime/dist/cli/squeal.mjs')
  return sp.run(args,cwd=self.r,env=env,text=True,capture_output=True,timeout=limit)
 def commit(self,msg):
  self.cmd('git','add','.');r=self.cmd('git','-c','user.name=probe','-c','user.email=probe@example.org','commit','--allow-empty','-qm',msg);assert r.returncode==0,r.stderr
 def cli(self,*a):
  prefix=['node',str(STABLE)] if self.bin==STABLE else [str(self.bin)]
  r=self.cmd(*prefix,*a)
  return r
 def hook(self,event):
  prefix=['node',str(STABLE)] if self.bin==STABLE else [str(self.bin)]
  env=dict(self.env)
  if self.bin==HEAD:env['SQUEAL_RUNNER_HOST']=str(ROOT/'drop-runtime/dist/cli/squeal.mjs')
  name='session-start' if event=='SessionStart' else 'post-tool-use'
  payload={'session_id':'review-'+self.r.name,'cwd':str(self.r),'hook_event_name':event,'source':'startup','tool_name':'Bash','tool_input':{'command':'true'}}
  r=sp.run(prefix+['hook','claude-code',name],cwd=self.r,env=env,input=json.dumps(payload),text=True,capture_output=True,timeout=30)
  emit(event='hook',phase=event,bin=str(self.bin),rc=r.returncode,out=r.stdout,err=r.stderr)
  return r.stdout
 def start(self):
  r=self.cli('start');emit(event='start',bin=str(self.bin),rc=r.returncode,out=r.stdout,err=r.stderr);return r
 def status(self,wait=0,paths=True):
  args=['status','--json']+(['--wait='+str(wait)] if wait else [])+(self.paths if paths else [])
  r=self.cli(*args)
  try:return json.loads(r.stdout)
  except Exception:return {'error':r.stderr,'output':r.stdout,'rc':r.returncode}
 def values(self,s):
  return {x['path']:(x.get('verdict') if x['state']=='current' else x['state']) for x in s.get('selection',{}).get('testFiles',[])}
 def db(self):
  p=self.common/'squeal/store.sqlite'
  if not p.exists():return {}
  with sqlite3.connect(f'file:{p}?mode=ro',uri=True) as db:
   return {'results':db.execute('select c.kind,c.test_path,r.key,r.outcome,r.run_id from results r join checks c on c.id=r.check_id order by c.test_path,r.key,c.kind').fetchall(),'keys':db.execute('select worktree_id,project,path,key,pending from test_file_keys order by worktree_id,project,path').fetchall(),'mark':db.execute("select value from meta where key='dev.upgrade.032-1108'").fetchall(),'remote':db.execute("select key from meta where key glob 'remote-machine:*'").fetchall(),'runs':db.execute('select id,test_files from runs order by started_at').fetchall()}
 def wire(self):
  p=self.h/'wire.jsonl';out=[]
  for line in (p.read_text().splitlines() if p.exists() else []):
   try:out.append(json.loads(line))
   except ValueError:pass
  return out
 def await_values(self,seconds=28):
  deadline=time.monotonic()+seconds;s={}
  while time.monotonic()<deadline:
   s=self.status(1200);v=self.values(s)
   if len(v)==len(self.paths) and all(x in ['pass','fail'] for x in v.values()):return s
   time.sleep(.1)
  return s
 def run(self):return self.cli('run','--all','--force','--wait=10000')
 def stop(self):
  try:self.cli('stop')
  except Exception as e:emit(event='stop-error',why=str(e))
 def oracle(self):
  out=self.h/'plain.json';r=self.cmd(str(self.r/'node_modules/.bin/vitest'),'run','--reporter=json','--outputFile='+str(out))
  j=json.loads(out.read_text());v={Path(t['name']).name:('pass' if t['status']=='passed' else 'fail') for t in j['testResults']}
  for name in [p for p in self.paths if p.endswith('.py')]:
   r=self.cmd('/tmp/pyenv/bin/python','-m','pytest','-q',name);v[name]='pass' if r.returncode==0 else 'fail' if r.returncode==1 else 'ERROR:'+str(r.returncode)
  return v
 def linked(self):
  r=self.h/'linked';a=self.cmd('git','worktree','add','-qb','linked',str(r));assert a.returncode==0,a.stderr
  shutil.copytree(self.r/'node_modules',r/'node_modules',symlinks=True);self.roots.append(r);return r

def seed(x,wrong=True):
 # Reproduce the earlier real-beta failure at restart, sampling only after the
 # new Tree export and before Run. Never edit during an observed test run.
 x.start();x.run();x.await_values()
 for attempt in range(12):
  bad=x.r/'data/bad.mjs'
  if bad.exists():bad.unlink();x.run();x.await_values()
  x.stop();begin=time.time_ns()//1000000;marks={}
  def mutate():
   until=time.monotonic()+15
   while time.monotonic()<until:
    if any(e.get('method')=='tree' and e['event']=='request' and e['at']>=begin for e in x.wire()):
     delay=[0,.05,.1,.2,.3,.4,.5,.6][attempt%8];time.sleep(delay)
     if wrong:put(bad,'bad')
     marks.update(at=time.time_ns()//1000000,delay=delay);return
    time.sleep(.003)
  t=threading.Thread(target=mutate);t.start();x.start();r=x.cli('run','--all','--force','--wait=1000');t.join(20)
  assert not t.is_alive(),'mutation thread hung'
  status=x.await_values();values=x.values(status);db=x.db();plain=x.oracle()
  events=[e for e in x.wire() if e['at']>=begin];runs=[e['at'] for e in events if e.get('method')=='run' and e['event']=='request']
  trees=[e['at'] for e in events if e.get('method')=='tree' and e['event']=='request']
  hit=bool(trees and runs and marks and min(trees)<=marks['at']<=min(runs))
  proven=wrong and hit and values.get('a.test.mjs')=='pass' and plain.get('a.test.mjs')=='fail'
  emit(event='seed',attempt=attempt,hit=hit,wrong=proven,marks=marks,wire=events,values=values,plain=plain,rows=db,observations=x.seen.read_text().splitlines() if x.seen.exists() else [],demandRc=r.returncode,status=status if len(values)!=len(x.paths) else None)
  if proven or not wrong:return proven
 return False

def upgrade(n,mode):
 x=F();ok=False
 try:
  proven=seed(x)
  # Seed the linked worktree with the same bad tree and old shared pass.
  old_hook=x.hook('SessionStart')+x.hook('PostToolUse');linked=x.linked();put(linked/'data/bad.mjs','bad');root=x.r;x.r=linked;x.start();x.cli('run','--all','--wait=10000');linked_before=x.await_values();linked_proven=x.values(linked_before).get('a.test.mjs')=='pass' and x.oracle().get('a.test.mjs')=='fail';x.r=root
  if mode not in ['live','live-hook']:
   for path in x.roots:
    x.r=path;x.stop()
   x.r=root
  else:put(root/'data/just-before.txt','new')
  x.bin=HEAD
  before=x.status();export=x.cli('export');at=x.cli('status','--at','HEAD','--json')
  reads=[{'when':'before','v':x.values(before),'exportRc':export.returncode,'exportErr':export.stderr,'at':at.stdout}]
  def start_at(path,hook=False):
   prefix=[str(HEAD)];env=dict(x.env,SQUEAL_RUNNER_HOST=str(ROOT/'drop-runtime/dist/cli/squeal.mjs'))
   if hook:
    r=sp.run(prefix+['hook','claude-code','session-start'],cwd=path,env=env,input=json.dumps({'session_id':'review','cwd':str(path)}),text=True,capture_output=True,timeout=30)
   else:r=sp.run(prefix+['start'],cwd=path,env=env,text=True,capture_output=True,timeout=30)
   emit(event='launch',mode=mode,root=str(path),rc=r.returncode,out=r.stdout,err=r.stderr)
  stop_poll=threading.Event()
  def poll():
   def sample():
    began=time.time_ns()//1000000;s=x.status();reads.append({'when':'poll','at':began,'doneAt':time.time_ns()//1000000,'v':x.values(s),'reason':s.get('selection',{}).get('reason')})
   with concurrent.futures.ThreadPoolExecutor(max_workers=16) as executor:
    while not stop_poll.is_set():
     executor.submit(sample);stop_poll.wait(.05)
  sampler=threading.Thread(target=poll);sampler.start()
  ts=[threading.Thread(target=start_at,args=(root,mode in ['hook','live-hook']))]
  if mode=='both':ts.append(threading.Thread(target=start_at,args=(linked,)))
  for t in ts:t.start()
  if mode=='kill':
   delay=RNG.uniform(0,.95);time.sleep(delay);mark_at_kill=x.db().get('mark')
   # Kill only the fixture owner, found by its own runtime process metadata.
   killed=[]
   for p in Path('/proc').iterdir():
    if not p.name.isdigit():continue
    try:
     cmd=(p/'cmdline').read_bytes().replace(b'\0',b' ')
     if b'--serve-live' in cmd and str(HEAD).encode() in cmd and str(root/'.git').encode() in cmd:
      os.kill(int(p.name),signal.SIGKILL);killed.append(int(p.name))
    except (OSError,ValueError):pass
   emit(event='kill',round=n,delay=delay,pids=killed,markAtKill=mark_at_kill)
  reads.append({'when':'during','v':x.values(x.status())})
  for t in ts:t.join(35)
  if mode=='kill':x.start()
  final=x.await_values();new_hook=x.hook('PostToolUse');stop_poll.set();sampler.join(45);after=x.db();oracle=x.oracle();v=x.values(final)
  emit(event='upgrade-result',round=n,mode=mode,provenSeed=proven,linkedProvenSeed=linked_proven,counted=proven and linked_proven and (mode!='kill' or bool(killed)),reads=reads,values=v,plain=oracle,mismatch={p:[a,oracle.get(p)] for p,a in v.items() if a in ['pass','fail'] and a!=oracle.get(p)},oldFailureDelivered=('red.test.mjs' in old_hook and 'test_red.py' in old_hook),unchangedFailureRetold=('red.test.mjs' in new_hook or 'test_red.py' in new_hook),unfinished=len(v)!=5 or any(a not in ['pass','fail'] for a in v.values()),db=after,status=final)
  x.stop();saved=x.db();x.start();x.await_values();emit(event='second-start',round=n,mode=mode,unchangedRows=saved==x.db(),db=x.db())
  put(root/'red.test.mjs',(root/'red.test.mjs').read_text().replace('throw Error("unchanged failure")',''))
  put(root/'test_red.py','def test_red():\n    assert True\n')
  fixed=x.await_values();recovery=x.hook('PostToolUse');again=x.hook('PostToolUse')
  emit(event='failure-fixed',round=n,mode=mode,values=x.values(fixed),recovery=recovery,again=again);ok=True
 finally:x.stop()
 return ok

def scope(n,kind):
 x=F(remote=False,separate=kind=='separate')
 try:
  if kind=='stable-removed':
   x.bin=STABLE;x.pool();x.start();x.run();x.await_values();x.stop();(x.h/'.config/squeal/pools.json').unlink();x.bin=OLD
  x.start();x.run();x.await_values();x.stop()
  if kind=='removed':
   x.pool();x.start();x.run();x.await_values();x.stop();(x.h/'.config/squeal/pools.json').unlink()
  if kind in ['configured','broken','separate']:x.pool()
  if kind=='broken':put(x.h/'.config/squeal/pools.json','{broken')
  before=x.db();seen_before=x.seen.read_text() if x.seen.exists() else '';x.bin=HEAD;status=x.status();x.start();after=x.db()
  if kind=='late':x.pool()
  if kind=='broken':x.pool()
  x.stop();x.start();final=x.await_values();end=x.db()
  emit(event='scope-result',round=n,kind=kind,before=before,afterFirst=after,afterSecond=end,values=x.values(final),rowsUnchanged=before['results']==end['results'],keysUnchanged=before['keys']==end['keys'],beforeStatus=status,zeroExecutions=seen_before==(x.seen.read_text() if x.seen.exists() else ''))
 finally:x.stop()

if CASE=='pilot':
 for name,fn in [('upgrade',lambda:upgrade(0,'start')),('local',lambda:scope(0,'local')),('broken',lambda:scope(0,'broken'))]:
  try:fn()
  except Exception as e:emit(event='invalid',name=name,why=str(e));traceback.print_exc()
elif CASE.startswith('A-'):
 mode=CASE[2:]
 for n in range(10):
  try:upgrade(n,mode)
  except Exception as e:emit(event='invalid',round=n,mode=mode,why=str(e));traceback.print_exc()
elif CASE.startswith('B-'):
 for n in range(10):
  try:scope(n,CASE[2:])
  except Exception as e:emit(event='invalid',round=n,kind=CASE,why=str(e));traceback.print_exc()
