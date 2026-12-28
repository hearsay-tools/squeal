import os,sys,json,time,tempfile,subprocess as sp,shutil,sqlite3,random,traceback
from pathlib import Path
SIDE,CASE=sys.argv[1:]; BIN=str(Path('rust/target/debug/squeal').resolve()); RNG=random.Random(1106)
def put(p,s):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def emit(**x):print(json.dumps(dict(side=SIDE,case=CASE,**x),sort_keys=True),flush=True)
class Fixture:
 def __init__(self,v,files):
  self.v=v;self.h=Path(tempfile.mkdtemp(prefix='rev1106-'));self.r=self.h/'repo';self.r.mkdir();self.mark=self.h/'seen';self.gate=self.h/'gate';self.paths=[]
  self.env=dict(HOME=str(self.h),PATH=str(self.h)+':'+os.environ['PATH'],TMPDIR=str(self.h),XDG_RUNTIME_DIR=str(self.h),GIT_NO_REPLACE_OBJECTS='1')
  self.cmd('git','init','-q');shutil.copytree(Path('/tmp/v'+v)/'node_modules',self.r/'node_modules',symlinks=True)
  for f in ['package.json','pnpm-lock.yaml']:shutil.copy(Path('/tmp/v'+v)/f,self.r/f)
  put(self.r/'.gitignore','node_modules/\n');put(self.r/'data/seed.mjs','good')
  put(self.r/'squeal.config.json',json.dumps(dict(runner=dict(tierSize=4,backlogTierSize=4),coverage=dict(enabled=False),baseline=dict(onStart='lookup-only'))))
  put(self.r/'vitest.config.mjs',"export default {test:{cache:false,include:['*.test.mjs'],setupFiles:['./setup.mjs'],maxWorkers:4}}")
  put(self.r/'setup.mjs',"import fs from 'node:fs';const names=fs.readdirSync('data');globalThis.bad=names.filter(n=>n.endsWith('.mjs')).some(n=>fs.readFileSync('data/'+n,'utf8').includes('bad'))||fs.existsSync('data/absent');")
  for n in files:self.add(n)
  self.commit('seed')
  pool=dict(target='fake',maxLeases=1,runners=['vitest'],lanes='all',planning='remote',whenLost='not-run',diskCheck=dict(enabled=False))
  put(self.h/'.config/squeal/pools.json',json.dumps(dict(pools=dict(box=pool),repositories={str(self.r):dict(start='on-demand',whenFull='wait',stack=['box'])})))
  put(self.h/'ssh','''#!/bin/sh
set -eu
for cmd;do :;done
printf '%s\n' "$cmd" >> "$HOME/ssh.log"
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
''');(self.h/'ssh').chmod(0o700)
 def add(self,n,held=False):
  self.paths.append(n)
  shell='printf "%s\\n" "$1" >> "$2"; '+('while [ -f "$3" ]; do sleep 0.01; done' if held else ':')
  put(self.r/n,"import {it} from 'vitest';import {execFileSync} from 'node:child_process';it('names',()=>{execFileSync('/bin/sh',['-c',"+json.dumps(shell)+",'probe',"+json.dumps(n)+","+json.dumps(str(self.mark))+","+json.dumps(str(self.gate))+"]);if(globalThis.bad)throw Error('bad names')},20000)")
 def cmd(self,*a,limit=35):
  r=sp.run(a,cwd=self.r,env=self.env,text=True,capture_output=True,timeout=limit)
  if a[0]=='git' and r.returncode:raise RuntimeError(r.stderr)
  return r
 def commit(self,msg):
  self.cmd('git','add','.');self.cmd('git','-c','user.name=probe','-c','user.email=t@example.org','commit','-qm',msg)
 def cli(self,*a):return self.cmd(BIN,*a)
 def start(self):
  r=self.cli('start');assert r.returncode==0,(r.stdout,r.stderr)
 def status(self,wait=0,paths=None):
  r=self.cli('status','--json',*(['--wait='+str(wait)] if wait else []),*(paths or self.paths))
  if not r.stdout:raise RuntimeError(r.stderr)
  return json.loads(r.stdout)
 def result(self,s):return {f['path']:(f.get('verdict') if f['state']=='current' else f['state']) for f in s['selection']['testFiles']}
 def records(self):return self.mark.read_text().splitlines() if self.mark.exists() else []
 def plain(self):
  p=self.h/'plain.json';r=self.cmd(str(self.r/'node_modules/.bin/vitest'),'run','--reporter=json','--outputFile='+str(p),limit=30)
  if not p.exists():return dict(error=(r.stdout+r.stderr)[-1500:])
  j=json.loads(p.read_text());return {str(Path(t['name']).relative_to(self.r)):('pass' if t['status']=='passed' else 'fail') for t in j['testResults']}
 def db(self):
  p=self.r/'.git/squeal/store.sqlite'
  if not p.exists():return {}
  with sqlite3.connect(f'file:{p}?mode=ro',uri=True) as db:return dict(keys=db.execute('select project,path,key from test_file_keys order by project,path').fetchall(),results=db.execute('select run_id,outcome,key from results order by recorded_at,check_id').fetchall())
 def close(self):
  self.gate.unlink(missing_ok=True)
  try:self.cli('stop')
  except Exception as e:emit(stopError=str(e))
def cold(n):
 x=Fixture('4.1.10' if n==4 else '5.0.3',[f't{i:02}.test.mjs' for i in range(12)])
 try:
  x.start();s=x.status(16000);records=x.records();db=x.db();plain=x.plain();observed=x.result(s)
  emit(round=n,version=x.v,result=observed,plain=plain,counts={p:records.count(p) for p in x.paths},db=db,complete=all(v=='pass' for v in observed.values()) and len(observed)==12,reason=s['selection'].get('reason'))
 finally:x.close()
def wrong(n):
 x=Fixture('4.1.10' if n%4==0 else '5.0.3',['a.test.mjs']);timing=['before-launch','after-launch','held','before-result','after-result'][n%5];action=['add','remove','rename','revert','branch'][n//5%5]
 try:
  if action=='remove':put(x.r/'data/bad.mjs','bad');x.commit('bad')
  if action=='rename':put(x.r/'data/bad.txt','bad');x.commit('rename seed')
  if action=='branch':
   x.cmd('git','checkout','-qb','bad');put(x.r/'data/bad.mjs','bad');x.commit('bad branch');x.cmd('git','checkout','-q','-')
  x.start();warm=x.status(10000);warmresult=x.result(warm)
  # The folder is watched and proven by the teacher before the new reader exists.
  x.add('b.test.mjs',True);x.commit('reader');put(x.gate,'held')
  if action=='branch':
   x.cmd('git','checkout','-q','bad');x.add('b.test.mjs',True);x.commit('reader bad');x.cmd('git','checkout','-q','-')
  def change():
   if action in ['add','branch']: 
    if action=='branch':x.cmd('git','checkout','-q','bad')
    else:put(x.r/'data/bad.mjs','bad')
   if action=='remove':(x.r/'data/bad.mjs').unlink()
   if action=='rename':(x.r/'data/bad.txt').rename(x.r/'data/bad.mjs')
   if action=='revert':
    put(x.r/'data/bad.mjs','bad');time.sleep(.06);x.status();(x.r/'data/bad.mjs').unlink()
  hit=False;before={}
  if timing=='before-launch':change()
  # A short named wait starts the remote lane and expires while its test is held.
  before=x.result(x.status(350,['b.test.mjs']))
  end=time.monotonic()+12
  while x.records().count('b.test.mjs')==0 and time.monotonic()<end:
   x.status();time.sleep(.04)
  entered=x.records().count('b.test.mjs')>0
  if not entered:emit(unfinished=n,why='new reader did not enter gate',warm=warmresult,before=before);return
  if timing in ['after-launch','held','before-result']:
   hit=True;time.sleep(RNG.randrange(0,100)/1000);change()
  x.gate.unlink();initial=x.status(10000,['b.test.mjs']);initialresult=x.result(initial)
  if timing=='after-result':change()
  final=x.status(10000);records=x.records();db=x.db();oracle=x.plain();observed=x.result(final)
  mismatch={p:[v,oracle.get(p)] for p,v in observed.items() if v in ['pass','fail'] and v!=oracle.get(p)}
  emit(round=n,version=x.v,timing=timing,action=action,betweenLaunchAndResult=hit,warm=warmresult,before=before,initial=initialresult,final=observed,plain=oracle,mismatch=mismatch,counts={p:records.count(p) for p in x.paths},db=db,reason=final['selection'].get('reason'))
 finally:x.close()
def run(n,fn):
 try:fn(n)
 except Exception as e:emit(unfinished=n,error=str(e));traceback.print_exc()
if CASE in ['pilot','A']:
 for n in range(1 if CASE=='pilot' else 5):run(n,cold)
if CASE.startswith('B'):
 part=int(CASE[1:])
 for n in range(part*10,part*10+10):run(n,wrong)
if CASE=='E':
 import pickle
 for n,folder in enumerate(['data','.']):
  x=Fixture('5.0.3',[f't{i:02}.test.mjs' for i in range(12)])
  put(x.r/'setup.mjs',"import fs from 'node:fs';const names=fs.readdirSync("+json.dumps(folder)+");globalThis.bad=fs.readFileSync('data/seed.mjs','utf8')!=='good'||fs.existsSync('data/absent');")
  x.commit('edge')
  try:
   x.start();s=x.status(16000);records=x.records();emit(edgeFolder=folder,result=x.result(s),counts={p:records.count(p) for p in x.paths},db=x.db(),plain=x.plain())
  finally:x.close()
 saved=Path('/tmp/rev1106-used.pickle')
 if SIDE=='base':x=Fixture('5.0.3',['a.test.mjs','b.test.mjs'])
 else:x=Fixture.__new__(Fixture);x.__dict__.update(pickle.loads(saved.read_bytes()))
 try:
  old=len(x.records());x.start();s=x.status(12000);new=len(x.records());emit(usedStore=True,before=old,after=new,result=x.result(s),db=x.db())
 finally:x.close()
 if SIDE=='base':saved.write_bytes(pickle.dumps(x.__dict__))
if CASE.startswith('R'):
 import threading
 def race(n):
  x=Fixture('4.1.10' if n%5==0 else '5.0.3',['a.test.mjs']);action=['add','remove','revert','revert'][n%4];held=n%2==0;delay=RNG.randrange(0,401);span=RNG.randrange(5,301);marks={};faults=[]
  try:
   if action=='remove':put(x.r/'data/bad.mjs','bad');x.commit('bad')
   x.start();warm=x.result(x.status(10000));x.cli('stop')
   # Stop is deliberate: the lookup-only restart must not start B before the timed demand.
   x.add('b.test.mjs',held)
   setup=x.r/'setup.mjs';put(setup,setup.read_text()+"globalThis.seenNames=names;globalThis.observedAt=Date.now();")
   body=x.r/'b.test.mjs';s=body.read_text();s=s.replace(json.dumps('b.test.mjs')+','+json.dumps(str(x.mark)),"JSON.stringify({file:'b.test.mjs',observedAt:globalThis.observedAt,names:globalThis.seenNames,bad:globalThis.bad}),"+json.dumps(str(x.mark)));put(body,s)
   x.commit('reader');x.start()
   if held:put(x.gate,'held')
   event=threading.Event()
   def change():
    try:
     event.wait();time.sleep(delay/1000);marks['mutationAt']=time.time_ns()//1000000
     if action=='remove':(x.r/'data/bad.mjs').unlink()
     else:put(x.r/'data/bad.mjs','bad')
     if action=='revert':
      time.sleep(span/1000);(x.r/'data/bad.mjs').unlink();marks['revertedAt']=time.time_ns()//1000000
    except Exception as e:faults.append(str(e))
   worker=threading.Thread(target=change);worker.start();marks['demandAt']=time.time_ns()//1000000;event.set()
   initial=x.result(x.status(350,['b.test.mjs']));worker.join(2);assert not worker.is_alive();x.gate.unlink(missing_ok=True)
   final=x.status(10000);records=[]
   for s in x.records():
    if s.startswith('{'):records.append(json.loads(s))
   db=x.db();oracle=x.plain();observed=x.result(final);mismatch={p:[v,oracle.get(p)] for p,v in observed.items() if v in ['pass','fail'] and v!=oracle.get(p)}
   emit(round=n,version=x.v,action=action,held=held,delayMs=delay,revertSpanMs=span,marks=marks,observations=records,warm=warm,initial=initial,final=observed,plain=oracle,mismatch=mismatch,faults=faults,db=db,reason=final['selection'].get('reason'))
  finally:x.close()
 part=int(CASE[1:]);count=10 if SIDE=='head' else 5
 for n in range(part*10,part*10+count):run(n,race)

if CASE.startswith('W'):
 import threading
 def race(n):
  x=Fixture('4.1.10' if n%5==0 else '5.0.3',['a.test.mjs','b.test.mjs']);action=['add','remove','revert','revert'][n%4];held=n%2==0;delay=RNG.randrange(0,401);span=RNG.randrange(5,301);marks={};faults=[]
  try:
   if action=='remove':put(x.r/'data/bad.mjs','bad');x.commit('bad')
   x.add('b.test.mjs',held);x.paths=['a.test.mjs','b.test.mjs']
   setup=x.r/'setup.mjs';put(setup,setup.read_text()+"globalThis.seenNames=names;globalThis.observedAt=Date.now();")
   body=x.r/'b.test.mjs';s=body.read_text();s=s.replace(json.dumps('b.test.mjs')+','+json.dumps(str(x.mark)),"JSON.stringify({file:'b.test.mjs',observedAt:globalThis.observedAt,names:globalThis.seenNames,bad:globalThis.bad}),"+json.dumps(str(x.mark)));put(body,s)
   x.commit('reader');x.start();warm=x.result(x.status(10000,['a.test.mjs']))
   already=[s for s in x.records() if s.startswith('{')]
   if already:emit(unfinished=n,why='B ran during A-only warmup',records=already);return
   if held:put(x.gate,'held')
   event=threading.Event()
   def change():
    try:
     event.wait();time.sleep(delay/1000);marks['mutationAt']=time.time_ns()//1000000
     if action=='remove':(x.r/'data/bad.mjs').unlink()
     else:put(x.r/'data/bad.mjs','bad')
     if action=='revert':
      time.sleep(span/1000);(x.r/'data/bad.mjs').unlink();marks['revertedAt']=time.time_ns()//1000000
    except Exception as e:faults.append(str(e))
   worker=threading.Thread(target=change);worker.start();marks['demandAt']=time.time_ns()//1000000;event.set()
   initial=x.result(x.status(350,['b.test.mjs']));worker.join(2);assert not worker.is_alive();x.gate.unlink(missing_ok=True)
   final=x.status(10000);records=[]
   for s in x.records():
    if s.startswith('{'):records.append(json.loads(s))
   db=x.db();oracle=x.plain();observed=x.result(final);mismatch={p:[v,oracle.get(p)] for p,v in observed.items() if v in ['pass','fail'] and v!=oracle.get(p)}
   emit(round=n,version=x.v,action=action,held=held,delayMs=delay,revertSpanMs=span,marks=marks,observations=records,warm=warm,initial=initial,final=observed,plain=oracle,mismatch=mismatch,faults=faults,db=db,reason=final['selection'].get('reason'))
  finally:x.close()
 part=int(CASE[1:]);count=10 if SIDE=='head' else 5
 for n in range(part*10,part*10+count):run(n,race)

if CASE=='S':
 import threading
 def race(n):
  x=Fixture('4.1.10' if n%5==0 else '5.0.3',['a.test.mjs']);action=['add','remove','revert','revert'][n%4];held=n%2==0;delay=RNG.randrange(0,401);span=RNG.randrange(5,301);marks={};faults=[]
  try:
   if action=='remove':put(x.r/'data/bad.mjs','bad');x.commit('bad')
   x.start();warm=x.result(x.status(10000));x.cli('stop')
   # Stop is deliberate: the lookup-only restart must not start B before the timed demand.
   x.add('b.test.mjs',held)
   setup=x.r/'setup.mjs';put(setup,setup.read_text()+"globalThis.seenNames=names;globalThis.observedAt=Date.now();")
   body=x.r/'b.test.mjs';s=body.read_text();s=s.replace(json.dumps('b.test.mjs')+','+json.dumps(str(x.mark)),"JSON.stringify({file:'b.test.mjs',observedAt:globalThis.observedAt,names:globalThis.seenNames,bad:globalThis.bad}),"+json.dumps(str(x.mark)));put(body,s)
   x.commit('reader');x.start()
   if held:put(x.gate,'held')
   event=threading.Event()
   def change():
    try:
     event.wait();time.sleep(delay/1000);marks['mutationAt']=time.time_ns()//1000000
     if action=='remove':(x.r/'data/bad.mjs').unlink()
     else:put(x.r/'data/bad.mjs','bad')
     if action=='revert':
      time.sleep(span/1000);(x.r/'data/bad.mjs').unlink();marks['revertedAt']=time.time_ns()//1000000
    except Exception as e:faults.append(str(e))
   worker=threading.Thread(target=change);worker.start();marks['demandAt']=time.time_ns()//1000000;event.set()
   initial=x.result(x.status(350,['b.test.mjs']));worker.join(2);assert not worker.is_alive();x.gate.unlink(missing_ok=True)
   final=x.status(10000);records=[]
   for s in x.records():
    if s.startswith('{'):records.append(json.loads(s))
   db=x.db();oracle=x.plain();observed=x.result(final);mismatch={p:[v,oracle.get(p)] for p,v in observed.items() if v in ['pass','fail'] and v!=oracle.get(p)}
   later=[];clock=time.monotonic()
   if mismatch:
    for pause in [.2,1,3,6]:
     time.sleep(max(0,pause-(time.monotonic()-clock)));st=x.status();later.append(dict(afterMs=round((time.monotonic()-clock)*1000),status=x.result(st)))
    forced=x.cli('run','--force','--wait=5000','b.test.mjs');later.append(dict(forcedCode=forced.returncode,forcedText=(forced.stdout+forced.stderr)[-1800:],status=x.result(x.status())))
   emit(round=n,version=x.v,action=action,held=held,delayMs=delay,revertSpanMs=span,marks=marks,observations=records,warm=warm,initial=initial,final=observed,plain=oracle,mismatch=mismatch,faults=faults,db=db,later=later,reason=final['selection'].get('reason'))
  finally:x.close()
 for n in [0,4]:run(n,race)
