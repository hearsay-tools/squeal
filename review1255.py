import concurrent.futures as cf, subprocess as sp, socket, os, sys, tempfile, time, threading as th, sqlite3, json, traceback, collections
from pathlib import Path
T=time.monotonic
sleep=time.sleep
os.umask(0o077)
tmp=Path(os.environ['TMPDIR'])
x='x.test.mjs'
body="import test from 'node:test'; import ok from './dep.mjs'; test('x',()=>{if(!ok) throw Error('dep');});"
failbody="import test from 'node:test'; test('x',()=>{throw Error('direct')});"
config={'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
class Fixture:
 def __init__(self,side,n,slow=False):
  self.bin=str(tmp/side/'squeal'); self.side=side; self.h=Path(tempfile.mkdtemp(dir=tmp)); self.roots=[self.h/c for c in 'abc'[:n]];self.a=a=self.roots[0]; a.mkdir()
  self.env=dict(HOME=str(self.h),PATH=os.environ['PATH'],TMPDIR=str(self.h),XDG_RUNTIME_DIR=str(self.h),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=os.path.abspath('plugins/claude-code/dist/cli/squeal.mjs'))
  def git(*args): sp.run(['git',*args],check=True,cwd=a,env=self.env)
  git('init','-q'); (a/x).write_text(body+ ("\ntest('slow',async()=>new Promise(r=>setTimeout(r,450)))" if slow else ""));(a/'dep.mjs').write_text('export default true;');(a/'squeal.config.json').write_text(json.dumps(config))
  git('add','.');git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
  for b in self.roots[1:]:git('worktree','add','-q','--detach',str(b))
  for r in self.roots:(r/'node_modules').mkdir()
  self.call(a,'start'); self.path=a/'.git/squeal/store.sqlite'; self.db=sqlite3.connect(self.path,isolation_level=None,timeout=4);self.q=self.db.execute
  self.ready(1)
 def ready(self,n):
  t=T()
  while T()-t<7:
   if self.q('select count(key) from test_file_keys').fetchone()[0]==n:return
   sleep(.025)
  raise Exception('not ready',self.keys(),self.call(self.a,'status','--json',check=False).stderr[:300])
 def keys(self):return self.q('select key,pending from test_file_keys order by rowid').fetchall()
 def call(self,r,*args,check=True):
  a=sp.run([self.bin,*args],env=self.env,cwd=r,capture_output=True,timeout=12)
  if check and a.returncode:raise Exception(args,a.returncode,a.stdout[-500:],a.stderr[-400:])
  return a
 def start(self):
  for b in self.roots[1:]:self.call(b,'start')
  self.ready(len(self.roots)); assert len(set(self.keys()))==1,self.keys()
 def stop(self):
  for r in self.roots:self.call(r,'stop',check=False)
 def counts(self):return [self.q('select count(*) from runs').fetchone()[0],sum(len(json.loads(v)) for v, in self.q("select value from meta where key='retries'"))]
 def race(self):
  self.q('begin immediate'); self.ws=[Wait(self,r,10000) for r in self.roots];self.boundary()
 def boundary(self):
  for w in self.ws:assert w.at.wait(3),('no record',w.calls,w.p.poll(),self.keys())
  sleep(.05);assert all(w.p.poll()==None and w.calls[-1]==7 for w in self.ws),[w.calls for w in self.ws]
 def park(self):
  self.call(self.a,'status','--wait=8000',x,'--json'); self.q('create temp table saved as select * from results'); assert self.q("select count(*) from saved where outcome='pass'").fetchone()[0]>0
  self.q('delete from results');self.q("delete from meta where key in ('retries','retries-asked')");self.start()
  self.old=self.keys()[0][0]; assert self.q('select count(*) from saved where key=?',(self.old,)).fetchone()[0]>0,(self.keys(),self.q('select key from saved').fetchall())
class Wait:
 def __init__(self,f,r,ms,down=False,stress=False,on=None):
  self.on=on; self.events=[];self.tags=[]
  self.at=th.Event();self.calls=[];self.looks=[];self.done=False;self.stress=stress
  self.out=tempfile.TemporaryFile(dir=tmp); self.err=tempfile.TemporaryFile(dir=tmp)
  env=f.env.copy()
  if not down:
   self.real=next((f.h/'squeal').glob('*.sock'));p=Path(tempfile.mkdtemp(dir=tmp));env['XDG_RUNTIME_DIR']=str(p);d=p/'squeal';d.mkdir();path=d/self.real.name;assert len(str(path))<104
   self.s=socket.socket(socket.AF_UNIX);self.s.bind(str(path));path.chmod(0o600);self.s.listen();self.s.settimeout(.4);self.path=f.path;th.Thread(target=self.relay,daemon=True).start()
  self.t=T(); self.p=sp.Popen([f.bin,'status','--json','--wait='+str(ms),x],cwd=r,env=env,stdout=self.out,stderr=self.err)
 def relay(self):
  def frame(s):
   def recv(n):
    b=s.recv(n,socket.MSG_WAITALL)
    if len(b)!=n:raise EOFError
    return b
   h=recv(4);return h+recv(int.from_bytes(h,'big'))
  db=sqlite3.connect(self.path,isolation_level=None) if self.stress else None
  with self.s:
   while not self.done:
    try:
     c,_=self.s.accept()
     with c,socket.socket(socket.AF_UNIX) as u:
      u.connect(str(self.real));c.sendall(frame(u)); req=frame(c);tag=req[4];self.calls.append(tag)
      if tag in (2,4):self.looks.append(T())
      u.sendall(req);a=frame(u)
      hit=tag==7 and self.calls.count(7)%2==0
      if self.on: self.on(self,tag)
      if hit and db:
       db.execute("update test_file_keys set key=substr(key,1,length(key)-1)||case substr(key,-1) when 'a' then 'b' else 'a' end")
      c.sendall(a)
      if hit:self.at.set()
    except (TimeoutError,EOFError,ConnectionError):pass
 def finish(self):
  _,st,ru=os.wait4(self.p.pid,0);self.done=True; self.p.returncode=os.waitstatus_to_exitcode(st); self.out.seek(0); self.err.seek(0);raw=self.out.read();err=self.err.read();
  if not raw: raise Exception(self.p.returncode,err[:200],self.calls[:30])
  v=json.loads(raw);w=v['wait'];assert v['selection']==w
  return dict(rc=self.p.returncode,word=w['result'],reason=w.get('reason'),out=w['outcome'],file=[(i['state'],i.get('verdict')) for i in w['testFiles']],asked=len(w.get('asked') or []),ms=w['waitedMs'],wall=round(1000*(T()-self.t),1),cpu=round(1000*(ru.ru_utime+ru.ru_stime),2),looks=len(self.looks),stat=self.calls.count(7),err=err[:110].decode())
def trial(case,ms,offset,i,side):
 f=Fixture(side,3 if case=='three' else 2 if case=='peer' else 1,case=='peer'); f.start();orig=f.keys()[0][0]; src=f.a
 def out(w):
  a=w.finish(); a.pop('err');a['at']=[round((v-w.t)*1000) for v in w.looks[:8]];return a
 try:
  if case=='three':
   f.race();f.q("update test_file_keys set pending='running' where worktree_id=(select id from worktrees where root=?)",(str(f.a),));f.q('commit');sleep(.23);f.q('update test_file_keys set pending=null where worktree_id=(select id from worktrees where root=?)',(str(f.a),));res=[out(w) for w in f.ws];print('THREE',side,i,'exit,asks,ms,looks',[(w['rc'],w['asked'],w['ms'],w['looks']) for w in res],'runs,retries',f.counts(),flush=True);return (case,side,tuple(w['rc'] for w in res),*f.counts())
  if case=='stress':
   w=Wait(f,f.a,ms,stress=True);a=out(w);print('STRESS',side,ms,a,f.counts(),flush=True);return case,side,a['rc']
  events=[];peer=[];db=sqlite3.connect(f.path,isolation_level=None,check_same_thread=False)
  def now(w):return round((T()-w.t)*1000)
  def hook(w,tag):
   n=w.calls.count(7); k=len(w.looks)
   if case=='peer':
    if n==2 and tag==7:
     db.execute("update test_file_keys set pending='running' where worktree_id=(select id from worktrees where root=?)",(str(f.a),));events.append(('move',now(w)))
    if tag==2 and k==2:
     db.execute('update test_file_keys set pending=null');events.append(('restore',now(w)))
    if n==5 and tag==7:
     peer.append(Wait(f,f.roots[1],ms));t=T()
     while T()-t<2:
      if db.execute("select count(*) from meta,json_each(meta.value) j where meta.key='retries' and json_extract(j.value,'$.end') is null").fetchone()[0]:
       events.append(('open',now(w)));break
      sleep(.003)
   elif tag==7 and n%2==0 and (k<=2 if case=='two' else now(w)<ms-offset):
    key=orig if (case=='two' and k==2) else orig+str(k)
    db.execute('update test_file_keys set key=?',(key,));events.append(('orig' if key==orig else 'swap',now(w)))
  w=Wait(f,src,ms,on=hook)
  if case=='late':
   sleep(max(0,(ms-offset)/1000-(T()-w.t)));f.q('update test_file_keys set key=?',(orig,));events.append(('orig',now(w)))
  a=out(w);b=[out(q) for q in peer]; print('TRIAL',case,side,i,ms,offset,a,'events',len(events),events[-5:],'peer',b,'runs,retries',f.counts(),flush=True)
  return case,ms,offset,side,a['rc'],tuple(q['rc'] for q in b),*f.counts()
 finally:
  if f.db.in_transaction:f.q('rollback')
  f.stop();f.db.close()
def attempt(args):
 try:return trial(*args)
 except Exception:
  print('PROBE_ERROR',args,traceback.format_exc()[-1400:],flush=True);return 'error'
trials=[('stress',ms,0,1) for ms in (1000,10000)]+[(k,ms,offset,i) for i in range(3) for k,ms,offset in [('two',4000,0),('two',1000,0),('late',3000,800),('late',3000,400),('late',3000,100),('peer',5000,0),('three',10000,0)]]
with cf.ThreadPoolExecutor(4) as pool:
 rows=list(pool.map(attempt,[(case,ms,off,i,s) for case,ms,off,i in trials for s in ('old','new')]))
 print('TOTAL',collections.Counter(rows),flush=True); assert 'error' not in rows
