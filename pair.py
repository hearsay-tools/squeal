import sys,subprocess as sp,os,json,fcntl,concurrent.futures as cf,time
from pathlib import Path
now=time.monotonic
sleep=time.sleep
T=Path(os.environ['TMPDIR']); W=Path.cwd(); file='x.test.mjs'
BUSY=['taskset','-c',str(min(os.sched_getaffinity(0)))]
P=cf.ThreadPoolExecutor(12)
class Trial:
 def __init__(self,k):
  self.k=k; home=T/k; self.r=home/'repo'; self.r.mkdir(parents=True,mode=0o700); home.chmod(0o700)
  self.cmd=[str(T/k/'squeal-bin')] if k!='stable' else ['node','--disable-warning=ExperimentalWarning',str(T/'ts/plugins/claude-code/dist/cli/squeal.mjs')]
  self.env=dict(HOME=str(home),XDG_RUNTIME_DIR=str(home),TMPDIR=str(home),PATH=os.environ['PATH'])
  if k!='stable':self.env['SQUEAL_RUNNER_HOST']=str(W/'plugins/claude-code/dist/cli/squeal.mjs')
  def git(*args): sp.run(['git',*args],check=True,cwd=self.r,env=self.env)
  git('init','-q'); (self.r/'node_modules').mkdir(); (self.r/'squeal.config.json').write_text('{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}'); self.edit(0); git('add','.'); git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
  self.lock=self.r/'.git/squeal/daemon-lifetime.lock'
  self.run('start'); ans=self.status(); print('seed',k,ans[1:]); assert ans[1]==0,ans
 def edit(self,i): (self.r/file).write_text("import test from 'node:test';test('case',()=>{"+("throw Error('new failure')" if i%2 else '')+"}); // "+str(i))
 def run(self,*args,busy=False):
  at=now(); a=sp.run((BUSY if busy else [])+self.cmd+list(args),cwd=self.r,env=self.env,capture_output=True,text=True,timeout=72); end=now()
  if args[0]!='status' and a.returncode!=0: raise RuntimeError((self.k,args,a.returncode,a.stdout[-500:],a.stderr[-500:]))
  if args[0]!='status':return end,a.returncode,round((end-at)*1000)
  if '--json' in args:
   v=json.loads(a.stdout); q=v.get('selection') or v.get('wait') or {}; note='/'.join(str(x) for x in [q.get('result'),q.get('reason') or q.get('outcome'),(v.get('daemon') or {}).get('state')]);
  else:note=';'.join(s for s in a.stdout.splitlines() if 'daemon' in s.lower() or 'Returned' in s)[-280:]
  return end,a.returncode,round((end-at)*1000),note
 def free(self):
  if self.k=='stable':return True
  with self.lock.open() as f:
   try:fcntl.flock(f,fcntl.LOCK_SH|fcntl.LOCK_NB);return True
   except BlockingIOError:return False
 def status(self,ms=60000,named=True,raw=False):return self.run('status',*([] if raw else ['--json']),*(['--wait',str(ms)] if ms is not None else []),*([file] if named else []))
 def pause(self,i,gap,load):
  before=self.status(); self.run('stop'); self.edit(i); t0=now(); mid=P.submit(self.status)
  if load:
   burners=[sp.Popen(BUSY+['python3','-c','import time;t=time.monotonic()+1.5\nwhile time.monotonic()<t: pass']) for _ in range(4)]
  sleep(max(0,t0+gap/1000-now())); free=self.free()
  t1=now(); proc=sp.Popen((BUSY if load else [])+self.cmd+['start'],cwd=self.r,env=self.env,stdout=sp.PIPE,stderr=sp.PIPE); launched=now()
  held=socket=None
  key=':'+str(self.lock.stat().st_ino)+' '
  while now()-t1<1 and proc.poll() is None:
   if not held and any('FLOCK' in l and 'WRITE' in l and key in l for l in Path('/proc/locks').read_text().splitlines()):held=now()
   if str(self.r.parent/'squeal/squeal-') in Path('/proc/net/unix').read_text():socket=now();break
   sleep(.001)
  out,err=proc.communicate(timeout=30); start=now(); assert proc.returncode==0,(out,err)
  after=self.status(); got=mid.result()
  if load:
   for b in burners:b.wait()
  print('PAIR',self.k,i,gap,'busy' if load else 'normal','free' if free else 'held','t_start/exec/held/socket/end/return',*[round((t-t0)*1000,2) if t else '-' for t in (t1,launched,held,socket,start,got[0])],'before/mid/after',before[1:],got[1:],after[1:]); return got[1]

def check(r,what,budgets):
 for ms in budgets:
  tasks=[P.submit(r.status,ms,n) for n in (True,False)]
  print(what,r.k,ms,*[task.result()[1:] for task in tasks])

import copy
base,head=both=[Trial('base'),Trial('head')]
for r in both:r.run('stop')
end=now()+5
while not all(r.free() for r in both) and now()<end:sleep(.05)
assert all(r.free() for r in both)
check(head,'ABSENT',[60000,None,0,100,900,1500]); check(base,'SHORT',[0,100,900,1500])
for r in both:r.run('start')
check(head,'ACTIVE',[None,0,100,900,1500])
gaps=[0,600,695,700,705,715,725,750,800,900,1000,1050,1100,1105,1110,1115,1120,1125,1130,1135,1140,1145,1150,1155,1160,1165,1170,1175,1180,1185,1190,1192,1194,1196,1198,1199,1200,1220,1250,1500,2000]
for i,g in enumerate(gaps,1):
 load=g in (695,715,1050,1105,1125,1145,1165,1185,1192,1196)
 if load: results=[r.pause(i,g,load) for r in both]
 else: results=[j.result() for j in [P.submit(r.pause,i,g,load) for r in both]]
 print('RESULT',i,g,results)
base.run('stop')
sib=copy.copy(head); sib.r=head.r.parent/'sibling'
sp.run(['git','worktree','add','-q','--detach',str(sib.r)],cwd=head.r,env=head.env,check=True)
(sib.r/'node_modules').mkdir(); sib.run('start'); print('sib seed',sib.status()[1:]); head.run('stop'); assert not head.free()
check(head,'SIBLING-ONLY',[None,0,100,900,1500,60000]); print('still serving sibling',sib.status()[1:]); sib.run('stop')
# A new listener appears during the window, then takes the waiting worktree in the 750ms described by the page.
for r in both:
 if r is base:
  r.other=copy.copy(r);r.other.r=r.r.parent/'sibling';sp.run(['git','worktree','add','-q','--detach',str(r.other.r)],cwd=r.r,env=r.env,check=True);(r.other.r/'node_modules').mkdir()
 else:r.other=sib
 assert r.free(); t0=now(); wait=P.submit(r.status); sleep(0.94); t1=r.other.run('start')[0]; sleep(max(0,t0+1.31-now())); t2=r.run('start')[0]; got=wait.result(); print('NEW-LISTENER',r.k,'sibling-started/own-started/wait-return',*[round((t-t0)*1000) for t in (t1,t2,got[0])],got[1:],r.status()[1:]); r.run('stop'); r.other.run('stop')
