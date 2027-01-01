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
import ctypes,collections,struct,statistics
r=Trial('head')
def processes():
 ids=[]
 for p in Path('/proc').glob('[0-9]*'):
  try:
   if os.readlink(p/'exe')!=r.cmd[0]: continue
   args=(p/'cmdline').read_bytes().split(b'\0')
   if b'--serve-live-inherited' in args: ids.append(int(p.name))
  except (OSError,ValueError):pass
 return ids
print('seed process count',len(processes())); assert len(processes())==1
r.run('stop')
libc=ctypes.CDLL(None,use_errno=True); fd=libc.inotify_init1(os.O_NONBLOCK|os.O_CLOEXEC); assert fd>=0
# Regular file events have 16 byte headers, and no name. Subscribe to close too so adjacent opens are less apt to coalesce.
assert libc.inotify_add_watch(fd,os.fsencode(r.lock),0x20|0x10|0x08)>=0
def drain():
 count=0
 while True:
  try:d=os.read(fd,65536)
  except BlockingIOError:return count
  count+=sum(bool(mask&0x20) for _,mask,_,_ in struct.iter_unpack('iIII',d))
opens=[]; times=[]; ids=set(); codes=collections.Counter(); waitms=[]
for i in range(200):
 until=now()+4
 while not r.free() or processes():
  assert now()<until,'still serving after stop'
  sleep(.01)
 drain(); waiting=[]
 for _ in range(5):
  waiting.append(P.submit(r.status,10000));sleep(.006)
 sleep(.067+(i%40)/1000)
 seen=drain(); opens.append(seen); assert seen>=5 and all(not j.done() for j in waiting),(i,seen)
 started=r.run('start'); times.append(started[2]); a=processes(); assert len(a)==1,(i,a)
 assert not r.free(),i
 replies=[j.result() for j in waiting]; b=processes(); assert b==a,(i,a,b)
 assert a[0] not in ids; ids.update(a)
 for _,code,ms,note in replies:
  codes[(code,note)]+=1; waitms.append(ms)
  assert (code,note)==(0,'pass/settled/alive'),(i,code,ms,note)
 r.run('stop')
 if (i+1)%10==0:print('LOCK',i+1,len(ids),codes,'opens',min(opens),sum(opens),'start ms',min(times),statistics.median(times),max(times),'wait ms',min(waitms),max(waitms))
print('DONE starts',len(ids),'waits',sum(codes.values()),'unique owners seen once per round')
