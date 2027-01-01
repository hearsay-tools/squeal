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
   burners=[sp.Popen(BUSY+['python3','-c','import time;t=time.monotonic()+1.3\nwhile time.monotonic()<t: pass']) for _ in range(4)]
  sleep(max(0,t0+gap/1000-now())); free=self.free(); t1=now(); start=self.run('start',busy=load); after=self.status(); got=mid.result()
  if load:
   for b in burners:b.wait()
  print('PAIR',self.k,i,gap,'busy' if load else 'normal','free' if free else 'held','t_start/end/return',*[round((t-t0)*1000) for t in (t1,start[0],got[0])],'before/mid/after',before[1:],got[1:],after[1:]); return got[1]
if __name__=='__main__':
 base,head=both=[Trial('base'),Trial('head')]
 for r in both:r.run('stop')
 end=now()+5
 while not all(r.free() for r in both) and now()<end:sleep(.05)
 print('free',*[r.free() for r in both]); assert all(r.free() for r in both)
 jobs=[(r.k,n,P.submit(r.status,60000,n,True)) for r in both for n in (True,False)]
 for k,n,j in jobs: print('ABSENT',k,n,j.result()[1:])
 for ms in [None,0,50,100,750]:
  jobs=[(r.k,n,P.submit(r.status,ms,n)) for r in both for n in (True,False)]
  for k,n,j in jobs: print('SHORT',k,n,ms,j.result()[1:])
 for r in both:r.run('start')
 gaps=[0,50,100,150,200,250,300,350,400,450,500,550,600,625,650,675,685,690,695,700,705,710,715,720,725,730,735,740,745,750,775,800,850,900,1000,1200,1500,2000]
 for i,g in enumerate(gaps,1):
  load=i in (1,6,11,14,16,19,23,26)
  # One loaded restart at a time to keep the controls comparable.
  if load: results=[r.pause(i,g,load) for r in both]
  else: results=[j.result() for j in [P.submit(r.pause,i,g,load) for r in both]]
  print('RESULT',i,g,results)
 for r in both:r.run('stop')
 stable=Trial('stable')
 for i,g in enumerate([700,750,800,850,900,1000,1200,1500,2000],1):stable.pause(i,g,False)
 stable.run('stop')
