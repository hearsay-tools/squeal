from first import *
import collections,signal
class Pool:
 def __init__(s):
  s.d=P(tempfile.mkdtemp(prefix='p'));s.trace=s.d/'trace';s.trace.touch();s.trees=[];s.h=s.d/'home';s.h.mkdir();c=s.h/'.config/squeal';c.mkdir(parents=True);(c/'config.json').write_text(json.dumps(dict(capacity=dict(hostSlots=2,backgroundShare=1))))
  s.env=dict(PATH=os.environ['PATH'],HOME=str(s.h),TMPDIR=str(s.d),XDG_RUNTIME_DIR=str(s.h),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8')
  s.js="import fs from 'node:fs'; const mark=x=>fs.appendFileSync('"+str(s.trace)+"',Date.now()+' '+process.pid+' '+x+'\\n');const nap=ms=>new Promise(r=>setTimeout(r,ms));\n"
 def repo(s,v,name,files,cfg,vitest=False):
  x=Trial.__new__(Trial);x.a=s.d/name;x.a.mkdir();x.roots=[x.a];x.d=s.d;x.trace=s.trace;x.db=x.a/'.git/squeal/store.sqlite';x.ver=v;x.kind=name;x.machine=False;x.env=dict(s.env);s.trees.append(x)
  if v=='stable':x.bin=stable
  else:x.bin=T/v/'squeal';x.env['SQUEAL_RUNNER_HOST']=str(T/v/'dist/cli/squeal.mjs')
  cfg=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),complexity=dict(enabled=False))|cfg
  if vitest:files|={'vitest.config.mjs':"export default {test:{cache:false,include:['*.test.mjs'],testTimeout:30000,hookTimeout:30000}};"};x.deps(x.a)
  else:cfg['nodeTest']=[dict(name='app',include=['**/*.test.mjs'])]
  files|={'package.json':'{"type":"module"}','.gitignore':'node_modules/\n','squeal.config.json':json.dumps(cfg)}
  for p,t in files.items():(x.a/p).write_text(t)
  x.git('init','-qb','main');x.commit();return x
 def spec(s,tag,delay,v=False,post=''):
  return s.js+("import {it} from 'vitest';" if v else "import it from 'node:test';")+f"it('works',async()=>{{mark('+{tag}');await nap({delay});mark('-{tag}');{post}}});"
 def quick(s,v,gated=False):
  limits=dict(maxParallel=1)
  if gated:limits['maxWorkers']=1
  x=s.repo(v,'fast',{'q.test.mjs':s.spec('Q0',20)},dict(checks=[dict(name='quick',at='edit',runner='nodeTest',limits=limits)]));x.start();wait(lambda:s.done(x,1));return x
 def low(s,v,n,per,delay,slow=False,prefix='low'):
  def files(i):return {f'l{j}.test.mjs':s.spec(f'L{i}_{j}',delay) for j in range(per)}
  cfg=dict(slow=dict(include=['*.test.mjs'],maxWorkers=1,maxParallel=2,quietMs=10,maxDeferMs=1)) if slow else dict(checks=[dict(name='low',at='edit',runner='nodeTest',limits=dict(priority='low',maxParallel=2))])
  x=s.repo(v,prefix,files(0),cfg)
  for i in range(1,n):
   w=s.d/(prefix+str(i));x.git('worktree','add','-qb',prefix+str(i),str(w));x.roots.append(w)
   for p,t in files(i).items():put(w/p,t)
  for w in x.roots:
   rc,msg=x.cli('start',root=w);assert rc==0,msg
  return x
 def done(s,x,count):
  rows=[r for w in x.roots for r in x.state(w)];return len(rows)==count and all(r[1:5]==('pass','current',None,'pass') for r in rows)
 def stop(s):
  for x in s.trees:
   try:x.stop()
   except Exception as e:log('stop error',e)
 def locks(s):
  files=list(s.h.rglob('pool.[0-9]*.lock'))
  if not files:files=list(s.d.rglob('pool.[0-9]*.lock'))
  held=[]
  for f in files:
   try:
    with contextlib.closing(sqlite3.connect(f.as_uri()+'?mode=ro',uri=True,timeout=0)) as c:c.execute('select count(*) from sqlite_master').fetchone()
   except sqlite3.OperationalError as e:
    if 'locked' not in str(e):raise
    held.append(f)
  return files,held
 def peaks(s):
  now=collections.Counter();peak=collections.Counter();started=[];ended=[]
  for t,p,k in s.trees[0].events():
   if k[0] not in '+-':continue
   d=1 if k[0]=='+' else -1
   for tag in [k[1],'all']:
    now[tag]+=d;peak[tag]=max(peak[tag],now[tag])
   (started if d==1 else ended).append(k[1:])
  return dict(peak),sorted(started)==sorted(ended),len(started)
 def dump(s):
  log('events',s.trees[0].events()[-75:]);log('locks',s.locks());
  for x in s.trees:log(x.kind,x.ver,x.cli('status')[1][:650],x.runs()[-2:])

def sample(v,other=None,n=2,stream=False,slow=False):
 p=Pool();gated=other!=None;other=other or v;per=4 if stream else 2;d=1300 if stream else 6000;label=(v,other,n,stream,gated,slow);log('BEGIN',label)
 try:
  quick=p.quick(v,gated);low=p.low(other,n-1,per,d,slow);wait(lambda:sum(1 for t,q,k in quick.events() if k.startswith('+L'))>=2,20);full=p.locks();sleep(.15 if stream else 1.5);delays=[];i=0
  while True:
   i+=1;at=ms();put(quick.a/'q.test.mjs',p.spec('Q'+str(i),90));starts=wait(lambda:quick.find('+Q'+str(i)),20);delays.append(starts[0]-at);wait(lambda:quick.find('-Q'+str(i)))
   if not stream or p.done(low,per*(n-1)) or i>=36:break
   sleep(.26)
  log('STREAM END',label,p.peaks(),'low ended',sum(1 for _,_,k in quick.events() if k.startswith('-L')));wait(lambda:p.done(low,per*(n-1)) and p.done(quick,1),180);sleep(.3);pk,finished,count=p.peaks();empty=p.locks();log('POOL',label,'delay',delays,'peak',pk,'finished',finished,'count',count,'low done',per*(n-1),'held/full,free',len(full[1]),len(empty[1]),'locks',len(full[0]));
  if not (finished and pk['L']<=2 and pk['all']<=(2 if gated else 3) and len(full[1])==2 and not empty[1]):p.dump();return False
  return True
 except Exception:traceback.print_exc();p.dump();return False
 finally:p.stop()

def many(v):
 p=Pool();cap={'A':2,'B':1};files={'lib.mjs':'export const value=1;'};checks=[]
 for name,m in cap.items():
  checks.append(dict(name='suite'+name,at='edit',runner='vitest',tests=[name+'*.test.mjs'],limits=dict(maxParallel=m)))
  for i in range(6):
   tag=name+str(i);files[tag+'.test.mjs']=p.js+"import {it} from 'vitest';import {value} from './lib.mjs';"+f"it('ok',async()=>{{mark('+{tag}_'+value);await nap(value==1?10:800);mark('-{tag}_'+value)}})"
 try:
  x=p.repo(v,'many',files,dict(checks=checks),True);x.start();wait(lambda:p.done(x,12),45);at=ms();put(x.a/'lib.mjs','export const value=2;');wait(lambda:len([k for _,_,k in x.events() if k.startswith('-') and k.endswith('_2')])>=12 and p.done(x,12),45)
  events=[e for e in x.events() if e[0]>=at];curr=collections.Counter();peaks=collections.Counter()
  for t,q,k in events:
   for nm in ['all',k[1]]:curr[nm]+=1 if k.startswith('+') else -1;peaks[nm]=max(curr[nm],peaks[nm])
  log('MANY',v,peaks,'events',[(t-at,q,k) for t,q,k in events]);return all(peaks[k]<=c for k,c in cap.items()) and peaks['all']<=3
 except Exception:traceback.print_exc();p.dump();return False
 finally:p.stop()

def retire(v,peer,mode):
 p=Pool();label=(v,peer,mode);log('RELEASE',label)
 try:
  cfg=dict(checks=[dict(name='gated',at='edit',runner='vitest',limits=dict(maxParallel=1,maxWorkers=1))]);text=p.spec('C0',12000,True)
  if mode=='crash':text=p.spec('C0',400,True,'process.exit(17)')
  x=p.repo(v,'victim',{'c.test.mjs':text},cfg,True);x.start();wait(lambda:x.find('+C0'));before=p.locks();at=ms();assert len(before[1])==1,before
  if mode=='cut':put(x.a/'c.test.mjs',p.spec('C1',1,True));wait(lambda:x.find('-C1') and p.done(x,1),25)
  elif mode=='stop':x.stop()
  elif mode=='daemon':
   # Kill only the isolated daemon proven to hold the scratch permit.
   ino=before[1][0].stat().st_ino
   pids={int(l.split()[4]) for l in P('/proc/locks').read_text().splitlines() if 'POSIX' in l and '->' not in l and l.split()[5].endswith(':'+str(ino))};assert len(pids)==1,pids
   pid=pids.pop();proc=P('/proc')/str(pid);cmd=(proc/'cmdline').read_bytes();assert (proc/'exe').readlink()==x.bin and b'--serve-live-inherited' in cmd.split(b'\0') and os.fsencode(x.a/'.git') in cmd and pid>1,(pid,cmd)
   os.kill(pid,signal.SIGKILL);wait(lambda:not alive(pid))
  else:wait(lambda:x.runs() and x.runs()[0][1]!=None,28);sleep(1.0)
  wait(lambda:not p.locks()[1],25);after=ms();log('LIVE AT RELEASE',label,x.live());assert not x.live()
  def marks():return [(int(ms()-m.stat().st_mtime*1000),json.loads(m.read_text()).get('grant')) for m in p.h.rglob('pool.mark.*') if not m.name.endswith('.tmp')]
  log('POST CRASH',label,after-at,'ms, no held place, marks ages ms / grants',marks())
  # A single fair share is possible while a mark is fresh. Keep 40 s of work queued across its expiry.
  other=p.low(peer,1,24,1700,prefix='reclaim');first=0;both=0;peak=0
  while ms()-after<105000:
   held=len(p.locks()[1]);peak=max(peak,held)
   if held>0 and not first:first=ms()-after;log('FIRST',first,marks())
   if held==2 and not both:both=ms()-after;log('BOTH',both,marks())
   if p.done(other,24):break
   sleep(.09)
  wait(lambda:not p.locks()[1]);events=[(t-after,k) for t,_,k in x.events() if 'L' in k];log('RECLAIM',first,both,peak,'done',p.done(other,24),'free',len(p.locks()[1]),'events',events);return peak==2 and p.done(other,24)
 except Exception:traceback.print_exc();p.dump();return False
 finally:p.stop()
if __name__=='__main__':assert retire('head','stable','daemon')
