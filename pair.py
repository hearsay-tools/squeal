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
import copy,socket
for tag in ['base','head']:
 r=Trial(tag); r.run('stop'); r.edit(1)
 sibling=copy.copy(r);sibling.r=r.r.parent/'sibling'
 sp.run(['git','worktree','add','-q','--detach',str(sibling.r)],cwd=r.r,env=r.env,check=True);(sibling.r/'node_modules').mkdir()
 assert r.free(); t0=now(); wait=P.submit(r.status); sleep(0.94); t1=sibling.run('start')[0]; sleep(max(0,t0+1.31-now())); t2=r.run('start')[0]; got=wait.result(); print('NEW-LISTENER',r.k,'sibling-started/own-started/wait-return',*[round((t-t0)*1000) for t in (t1,t2,got[0])],got[1:],r.status()[1:]); r.run('stop')
 if tag=='head':
  print('SIBLING-ONLY',r.status()[1:],r.status(60000,False)[1:],'sibling',sibling.status()[1:]); assert not r.free()
  # Same isolated socket substitution as the regression test, with two appearances after the lock grace.
  sockets=list(r.r.parent.rglob('squeal-*.sock')); print('socket count',len(sockets))
  if len(sockets)==1:
   real=sockets[0]; kept=real.with_suffix('.kept'); dead=real.with_suffix('.dead')
   def hide():
    with socket.socket(socket.AF_UNIX) as s:s.bind(str(dead))
    dead.chmod(0o600);os.link(real,kept);dead.rename(real)
   hide(); t0=now(); wait=P.submit(r.status,20000); sleep(10.4); kept.rename(real); t1=now(); sleep(.19); hide(); sleep(.22); kept.rename(real); t2=now(); got=wait.result(); print('FLICKER first/second/end',*[round((t-t0)*1000) for t in (t1,t2,got[0])],got[1:]); print('sibling',sibling.status()[1:])
 sibling.run('stop')
