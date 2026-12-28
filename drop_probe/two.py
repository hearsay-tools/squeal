"""Second review of the one-time drop: proven wrong pass in BOTH worktrees, then the upgrade."""
import json,os,random,signal,sqlite3,subprocess as sp,sys,threading,time,traceback,concurrent.futures
from pathlib import Path
CASE,PART,ROUNDS=sys.argv[1],int(sys.argv[2]),int(sys.argv[3])
sys.argv=['two','library']
import run
from run import F,HEAD,OLD,STABLE,ROOT,put,emit
RNG=random.Random(f'{CASE}{PART}')
if CASE.startswith('MUT-'):
 HEAD=run.HEAD=ROOT/'drop-runtime/squeal-mut'
A='a.test.mjs'
PY=('test_right.py','test_red.py')
def pytest_on(x,on):
 """The wrong pass is seeded with Vitest only: a second remote runner makes beta.245 sync again before the first Run."""
 c=json.loads((x.r/'squeal.config.json').read_text());q=x.h/'.config/squeal/pools.json';g=json.loads(q.read_text())
 if on:
  put(x.r/'test_right.py',"def test_right():\n    assert True\n");put(x.r/'test_red.py',"def test_red():\n    assert False, 'unchanged failure'\n")
  c['pytest']=[{'name':'py','include':['test_*.py'],'python':'/tmp/pyenv/bin/python'}];x.paths=[p for p in x.paths if p not in PY]+['test_right.py','test_red.py']
 else:
  for f in PY:(x.r/f).unlink(missing_ok=True)
  c.pop('pytest',None);x.paths=[p for p in x.paths if p not in PY]
 g['pools']['box'].update(runners=['vitest','pytest'] if on else ['vitest'],maxLeases=3 if on else 2);put(q,json.dumps(g));put(x.r/'squeal.config.json',json.dumps(c));x.commit('pytest '+str(on))
now=lambda:time.time_ns()//1000000
def env(x):return dict(x.env,SQUEAL_RUNNER_HOST=str(ROOT/'drop-runtime/dist/cli/squeal.mjs'))
# The current worktree is per thread: polls must not move the main thread.
_tl=threading.local()
F.r=property(lambda self:getattr(_tl,'r',None) or self._r,lambda self,v:setattr(self,'_r',v))
def at(x,root,fn):
 old=getattr(_tl,'r',None);_tl.r=root
 try:return fn()
 finally:_tl.r=old
def head(x,root,*a):return sp.run([str(HEAD),*a],cwd=root,env=env(x),text=True,capture_output=True,timeout=45)
def install(x,version):
 src=ROOT/('assets245' if version.endswith('245') else 'assets246');b=OLD if version.endswith('245') else HEAD
 r=sp.run([str(x.h/'.local/bin/squeal') if version.endswith('246') else str(b),'update','--version',version,'--source',str(src),'--yes'],cwd=x.h,env=x.env,text=True,capture_output=True,timeout=90)
 return dict(rc=r.returncode,out=r.stdout[-900:],err=r.stderr[-500:])
def rows(x):
 with sqlite3.connect(f'file:{x.common}/squeal/store.sqlite?mode=ro',uri=True,timeout=10) as db:
  ids={r[0] for r in db.execute("select r.run_id from results r join checks c on c.id=r.check_id where c.kind in('test','file')")}
  n=dict(db.execute("select run_id,count(*) from results r join checks c on c.id=r.check_id where c.kind in('test','file') group by 1"))
  a=db.execute("select r.key,r.outcome,r.run_id from results r join checks c on c.id=r.check_id where c.test_path=? and c.kind='test'",[A]).fetchall()
  k=db.execute('select worktree_id,path,key,pending from test_file_keys order by 1,2').fetchall()
  m=bool(db.execute("select 1 from meta where key='dev.upgrade.032-1108'").fetchall())
 return dict(ids=ids,n=n,a=a,keys=k,mark=m)
def st(x,root,wait=0):return at(x,root,lambda:x.status(wait))
def settle(x,root):return at(x,root,x.await_values)
def oracle(x,root):return at(x,root,x.oracle)
def verdict_at(x,root):
 r=at(x,root,lambda:x.cli('status','--at','HEAD','--json'))
 try:return next((json.dumps(f['at']) for f in json.loads(r.stdout)['files'] if f['path']==A),'absent')
 except Exception as e:return 'ERR '+(r.stderr or str(e))[-200:]
def seed_both(x,need_linked=True):
 """Edit after the Tree manifest was sent, before the first Run request, no other edit."""
 pytest_on(x,False);x.start();x.run();x.await_values();linked=None;main=x.r;log=[];py=True
 for attempt in range(12):
  bad=main/'data/bad.mjs'
  if linked:
   at(x,linked,x.stop);x.cmd('git','worktree','remove','--force',str(linked));x.cmd('git','branch','-D','linked');x.roots=[main];linked=None
  if bad.exists():
   x.stop();bad.unlink();x.commit('good again');pytest_on(x,False);x.start();x.run();x.await_values()
  x.stop();begin=now();marks={}
  def mutate():
   until=time.monotonic()+15
   while time.monotonic()<until:
    if any(e.get('method')=='tree' and e['event']=='request' and e['at']>=begin for e in x.wire()):
     d=RNG.uniform(.05,.6);time.sleep(d);put(bad,f'bad {attempt}');marks.update(at=now(),delay=round(d,3));return
    time.sleep(.003)
  t=threading.Thread(target=mutate);t.start();x.start();x.cli('run','--all','--force','--wait=1000');t.join(20)
  s=x.await_values();v=x.values(s).get(A);p=x.oracle().get(A)
  ev=[e for e in x.wire() if e['at']>=begin];first=lambda m:min([e['at'] for e in ev if e.get('method')==m and e['event']=='request'],default=None)
  tree,rn=first('tree'),first('run');hit=bool(tree and rn and marks and tree<=marks['at']<=rn)
  a=dict(attempt=attempt,trees=sum(e.get('method')=='tree' and e['event']=='request' for e in ev),delay=marks.get('delay'),treeToEdit=marks.get('at',0)-(tree or 0),editToRun=(rn or 0)-marks.get('at',0),hit=hit,main=[v,p]);log.append(a)
  if not(v=='pass' and p=='fail'):continue
  if not need_linked:return True,None,log
  if py:x.stop();pytest_on(x,True);x.start();x.cli('run','--all','--wait=10000')
  x.commit('the bad file is committed');s=x.await_values()
  a['pytest']=py;a['mainCommitted']=x.values(s).get(A);a['all']=x.values(s)
  if a['mainCommitted']!='pass':py=attempt%2==0;continue
  linked=x.linked()
  at(x,linked,x.start);s=settle(x,linked);lv=x.values(s).get(A)
  if lv not in('pass','fail'):at(x,linked,lambda:x.cli('run','--all','--wait=10000'));s=settle(x,linked);lv=x.values(s).get(A)
  a['linked']=[lv,oracle(x,linked).get(A)]
  if a['mainCommitted']=='pass' and a['linked']==['pass','fail']:return True,linked,log
 return False,linked,log
def daemons(x):
 out=[]
 for p in Path('/proc').iterdir():
  if p.name.isdigit():
   try:cmd=(p/'cmdline').read_bytes().replace(b'\0',b' ')
   except OSError:continue
   if b'--serve-live' in cmd and str(x.common).encode() in cmd:out.append((int(p.name),str(HEAD).encode() in cmd))
 return out
def launch(x,root,hook):
 b=str(HEAD if x.bin!=x.h/'.local/bin/squeal' else x.bin);a=[b,'hook','claude-code','session-start'] if hook else [b,'start']
 r=sp.run(a,cwd=root,env=env(x) if b==str(HEAD) else x.env,input=json.dumps({'session_id':'newcomer-'+root.name,'cwd':str(root),'hook_event_name':'SessionStart','source':'startup'}) if hook else None,text=True,capture_output=True,timeout=40)
 return dict(root=root.name,hook=hook,rc=r.returncode,err=r.stderr[-300:],out=r.stdout[-1200:])
def upgrade(n,mode):
 x=F();main=x.r;inst=None
 try:
  if mode=='update':
   inst=[install(x,'0.2.0-beta.245')];x.bin=x.h/'.local/bin/squeal';assert inst[0]['rc']==0,inst
  ok,linked,log=seed_both(x)
  if not ok:emit(event='NOSEED',case=CASE,round=n,seed=log);return False
  told=x.hook('SessionStart')+x.hook('PostToolUse')
  at(x,linked,lambda:x.hook('SessionStart')) if linked else None
  old=rows(x);oldAt=verdict_at(x,main);oldExport=x.cli('export').returncode
  for q in main.glob('squeal-results-*'):q.unlink()
  live=mode in('live','update')
  if live:
   edit='data/just.txt' if n%2 else 'notes.md'
   for r in(main,linked):put(r/edit,'just before')
   aliveBefore=daemons(x)
  else:
   # `squeal stop` also keeps hooks from starting it: a reboot does not.
   if mode=='hook' or(mode=='kill' and n%2==1):
    for p,_ in daemons(x):os.kill(p,signal.SIGKILL)
    time.sleep(.3)
   else:
    for r in(main,linked):at(x,r,x.stop)
   edit=None;aliveBefore=daemons(x)
  if mode!='update':x.bin=HEAD
  polls=[];stop=threading.Event()
  def sample(root,when):
   t=now()
   try:s=json.loads(head(x,root,'status','--json',*x.paths).stdout);f=next((f for f in s.get('selection',{}).get('testFiles',[]) if f['path']==A),{})
   except Exception as e:polls.append([t,now(),root.name,when,'ERR',repr(e)[:80],None]);return
   polls.append([t,now(),root.name,when,f.get('state'),f.get('verdict'),s.get('selection',{}).get('reason')])
  before={}
  if not live:
   sample(main,'before');sample(linked,'before')
   e=x.cli('export');before=dict(at=verdict_at(x,main),exportRc=e.returncode,exportErr=e.stderr[-120:],plain=x.cli('status').stdout[-900:])
  def poll():
   with concurrent.futures.ThreadPoolExecutor(8) as ex:
    i=0
    while not stop.is_set():
     root=main if i%2==0 else linked
     ex.submit(sample,root,'poll');i+=1;stop.wait(.05)
  sampler=threading.Thread(target=poll);sampler.start();time.sleep(.06);L=[];kills=[];t0=now()
  hook=mode=='hook' or(mode in('kill','live','update') and n%2==1)
  def go(root):L.append(launch(x,root,hook))
  ts=[threading.Thread(target=go,args=(main,))]
  if mode=='update':inst.append(install(x,'0.2.0-beta.246'))
  if mode=='both' or(live and n%4<2):ts.append(threading.Thread(target=go,args=(linked,)))
  base=max(int(q) for q in os.listdir('/proc') if q.isdigit())
  def fresh():
   for q in os.listdir('/proc'):
    if q.isdigit() and int(q)>base:
     try:c=open(f'/proc/{q}/cmdline','rb').read()
     except OSError:continue
     if b'--serve-live' in c and str(HEAD).encode() in c and b'systemd-run' not in c:return int(q)
  for t in ts:t.start()
  refused=None
  if mode=='live':
   for t in ts:t.join(45)
   refused=[l['rc'] for l in L];stops=[head(x,r,'stop').returncode for r in(main,linked)];refused.append(stops)
   if any(h is False for p,h in daemons(x)):
    x.bin=OLD
    for r in(main,linked):at(x,r,x.stop)
    x.bin=HEAD;refused.append('stopped by beta.245')
   hook=False;ts=[threading.Thread(target=go,args=(r,)) for r in(main,linked)]
   for t in ts:t.start()
  if mode=='kill':
   for _ in range(4):
    until=time.monotonic()+10;pid=None
    while time.monotonic()<until and not pid:pid=fresh()
    if not pid:break
    d=RNG.choice([0,RNG.uniform(0,.01),RNG.uniform(0,.03),RNG.uniform(0,.09)]);time.sleep(d);base=pid
    try:os.kill(pid,signal.SIGKILL)
    except OSError:continue
    time.sleep(.02);r=rows(x);left=len(r['ids']&old['ids']);kills.append(dict(delay=round(d,3),mark=r['mark'],oldRunsLeft=left,consistent=(left==0)==r['mark']))
    if r['mark']:break
    t=threading.Thread(target=go,args=(main,));t.start();ts.append(t)
  for t in ts:t.join(45)
  stag=None
  if len(ts)==1 or mode=='kill':L.append(launch(x,linked,False))
  if mode=='kill':x.start()
  fm=settle(x,main);fl=settle(x,linked);news=x.hook('PostToolUse');newsL=at(x,linked,lambda:x.hook('PostToolUse'))
  stop.set();sampler.join(60);end=rows(x);res={}
  for name,root,f in(('main',main,fm),('linked',linked,fl)):
   v=x.values(f);p=oracle(x,root);res[name]=dict(values=v,plain=p,mismatch={k:[a,p.get(k)] for k,a in v.items() if a in('pass','fail') and a!=p.get(k)},unfinished=[k for k in x.paths if v.get(k) not in('pass','fail')])
  back=None
  if edit:
   (main/edit).unlink();time.sleep(.4);back=x.values(settle(x,main)).get(A)
  headAt=verdict_at(x,main)
  third=main.parent/'third';x.cmd('git','worktree','add','-qb','third',str(third));import shutil
  shutil.copytree(main/'node_modules',third/'node_modules',symlinks=True)
  at(x,third,x.start);tv=x.values(settle(x,third)).get(A)
  wrong=[p for p in polls if p[4]=='current' and p[5]=='pass'];errs=[p for p in polls if p[4]=='ERR']
  states={}
  for p in polls:states[f'{p[2]}:{p[3]}:{p[4]}/{p[5]}/{p[6]}']=states.get(f'{p[2]}:{p[3]}:{p[4]}/{p[5]}/{p[6]}',0)+1
  retold=[k for k in('red.test.mjs','test_red.py') if k in told and(k in news or k in newsL)]
  counted=ok and(mode!='kill' or bool(kills))
  leftover=sorted(end['ids']&old['ids'])
  fault=bool(wrong or res['main']['mismatch'] or res['linked']['mismatch'] or back=='pass' or tv=='pass' or 'pass' in headAt or leftover or retold or any(not k['consistent'] for k in kills) or 'pass' in str(before.get('at')))
  opened=['registered at revision' in o for o in(news,newsL)]
  emit(event='ROUND',case=CASE,part=PART,round=n,mode=mode,openedAgain=opened,counted=counted,FAULT=fault,seed=log,edit=edit,daemonsBefore=len(aliveBefore),oldAt=oldAt,oldExportRc=oldExport,before=before,polls=len(polls),pollErrors=len(errs),pollStates=states,wrongPolls=wrong[:5],firstLaunchAt=t0,firstPoll=min(p[0] for p in polls) if polls else None,launches=L if n==0 else[{k:l[k] for k in('root','hook','rc','err')} for l in L],kills=kills,stagger=stag,refused=refused,installs=inst,daemonsAfter=daemons(x),keysPending=[k for k in end['keys'] if k[3]],result=res,afterEditBack=back,headAt=headAt,third=tv,oldRowsBefore=len(old['ids']),leftover=leftover,mark=end['mark'],toldBefore=[k for k in('red.test.mjs','test_red.py') if k in told],news=news[-700:],newsLinked=newsL[-700:],retold=retold,aBefore=old['a'],aAfter=end['a'])
  return counted
 finally:
  for r in x.roots:
   try:at(x,r,x.stop)
   except Exception:pass
def back(n,via):
 x=F();main=x.r
 try:
  ok,linked,log=seed_both(x);old=rows(x)
  if not ok:emit(event='NOSEED',case=CASE,round=n,seed=log);return False
  for r in(main,linked):at(x,r,x.stop)
  out={}
  def phase(name,b):
   x.bin=b;polls=[]
   for r in(main,linked):
    rc=at(x,r,x.start).returncode
    for _ in range(6):
     v=x.values(st(x,r)).get(A);polls.append(v)
    if b==STABLE:at(x,r,lambda:x.cli('run','--all','--wait=20000'))
    f=settle(x,r);v=x.values(f);p=oracle(x,r)
    out[f'{name}:{r.name}']=dict(rc=rc,values=v,polls=polls[-6:],mismatch={k:[a,p.get(k)] for k,a in v.items() if a in('pass','fail') and a!=p.get(k)},unfinished=[k for k in x.paths if v.get(k) not in('pass','fail')])
   for r in(main,linked):at(x,r,x.stop)
   return rows(x)
  N=OLD if via.startswith('control') else HEAD;h1=phase('head1',N)
  for r in(main,linked):put(r/'data/later.txt','work for the older program')
  mid=phase(via,STABLE if 'stable' in via else OLD);h2=phase('head2',N);x.bin=N
  for r in(main,linked):
   at(x,r,x.start);at(x,r,lambda:x.cli('run','--all','--wait=20000'));f=settle(x,r);v=x.values(f);p=oracle(x,r)
   out[f'afterRun:{r.name}']=dict(rc=0,values=v,polls=[],mismatch={k:[a,p.get(k)] for k,a in v.items() if a in('pass','fail') and a!=p.get(k)},unfinished=[k for k in x.paths if v.get(k) not in('pass','fail')])
  lost=[i for i in mid['n'] if mid['n'][i]>h2['n'].get(i,0)]
  bad=any(o['mismatch'] or 'pass' in o['polls'] or o['rc'] for o in out.values())
  emit(event='ROUND',case=CASE,round=n,part=PART,counted=ok,FAULT=bool(bad or lost or set(old['ids'])&set(h1['ids'])),seed=log,phases=out,oldLeftAfterHead1=len(old['ids']&h1['ids']),rowsPerRun=dict(head1=h1['n'],middle=mid['n'],head2=h2['n']),lostRuns=lost,marks=[h1['mark'],mid['mark'],h2['mark']])
  return ok
 finally:
  for r in x.roots:
   try:at(x,r,x.stop)
   except Exception:pass
done=0;t0=time.monotonic()
for n in range(PART*100,PART*100+ROUNDS+4):
 if done>=ROUNDS or time.monotonic()-t0>1100:break
 try:
  mode=CASE.split('-',1)[1]
  done+=bool(back(n,mode) if CASE.startswith('C-') else upgrade(n,mode))
 except Exception as e:emit(event='INVALID',case=CASE,round=n,why=repr(e)[:600]);traceback.print_exc()
emit(event='END',case=CASE,part=PART,counted=done,seconds=round(time.monotonic()-t0))
