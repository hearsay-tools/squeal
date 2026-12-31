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
 def __init__(self,side,n):
  self.bin=str(tmp/side/'squeal'); self.side=side; self.h=Path(tempfile.mkdtemp(dir=tmp)); self.roots=[self.h/c for c in 'abc'[:n]];self.a=a=self.roots[0]; a.mkdir()
  self.env=dict(HOME=str(self.h),PATH=os.environ['PATH'],TMPDIR=str(self.h),XDG_RUNTIME_DIR=str(self.h),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=os.path.abspath('plugins/claude-code/dist/cli/squeal.mjs'))
  def git(*args): sp.run(['git',*args],check=True,cwd=a,env=self.env)
  git('init','-q'); (a/x).write_text(body);(a/'dep.mjs').write_text('export default true;');(a/'squeal.config.json').write_text(json.dumps(config))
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
 def __init__(self,f,r,ms,down=False,stress=False):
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
def bad(w):return w['rc']==0 or w['word']=='pass' or ('current','pass') in map(tuple,w['file'])
def run(case,side,i):
 f=Fixture(side,3 if case=='three' else 2 if case in ('change','dep','rename') else 1)
 try:
  if case in ('change','dep','rename'):
   f.park();b=f.roots[1];f.q('begin immediate');w=Wait(f,b,5500);f.ws=[w];f.boundary();tags=list(w.calls)
   if case=='change':(b/x).write_text(failbody)
   elif case=='dep':(b/'dep.mjs').write_text('export default false;')
   else:(b/x).rename(b/'gone.mjs')
   assert f.q("update test_file_keys set pending='running' where worktree_id=(select id from worktrees where root=?)",(str(b),)).rowcount==1
   f.q('insert or replace into results select * from saved');sleep(.04);f.q('commit');res=w.finish()
   after=f.call(b,'status','--json','--wait=5000',x,check=False) if case!='rename' else f.call(b,'status','--json',x,check=False)
   a=json.loads(after.stdout)['selection']; newkeys=[k[:8] if k else None for k,p in f.keys()];saved=f.q("select distinct substr(key,1,8),outcome from results").fetchall()
   print('EDIT',side,case,i,tags if i==0 else len(tags),res,'next',after.returncode,a['result'],a.get('reason'),'old',f.old[:8],'keys',newkeys,'results',saved,'WRONG' if bad(res) else 'safe',flush=True)
   if i==0:
    fault=dict(res,word='pass',rc=0);assert bad(fault);print('PLANT',side,case,'substitute old pass 0 => WRONG')
   return (case,side,res['rc'],after.returncode,bad(res))
  if case=='three':
   f.start();f.race();f.q("update test_file_keys set pending='running' where worktree_id=(select id from worktrees where root=?)",(str(f.a),));f.q('commit');sleep(.23);f.q('update test_file_keys set pending=null where worktree_id=(select id from worktrees where root=?)',(str(f.a),));res=[w.finish() for w in f.ws];sleep(.18);print('THREE',side,i,'exit,asks,looks',[(w['rc'],w['asked'],w['looks']) for w in res],'runs,retries',f.counts(),flush=True);return (case,side,*f.counts())
  down=case=='down';ms=i*1000
  if down:f.stop()
  if case=='churn':f.q('begin immediate')
  w=Wait(f,f.a,ms,down,case=='stress');f.ws=[w];n=0
  if case=='churn':
   f.boundary(); f.q("update test_file_keys set pending='running'"); f.q('commit')
  quit=th.Event()
  def mutate():
   nonlocal n
   db=sqlite3.connect(f.path,isolation_level=None)
   while not quit.is_set():
    db.execute('update test_file_keys set pending=?',(('queued','running')[n%2],)); n+=1;quit.wait(.13)
  if case!='stress':th.Thread(target=mutate,daemon=True).start()
  res=w.finish();quit.set(); print('TIME',case,side,i,res,'rewrites',n,'trace',w.calls[:20],flush=True);return case,side,i,res['rc']
 finally:
  if f.db.in_transaction:f.q('rollback')
  f.stop();f.db.close()
def attempt(args):
 try:return run(*args)
 except Exception:
  print('PROBE_ERROR',args,traceback.format_exc()[-1300:],flush=True);return 'error'
mode=sys.argv[1];tests={'edit':[(k,i) for i in range(40) for k in ('change','dep')]+[('rename',i) for i in range(4)],'clock':[(k,i) for i in (60,10,1) for k in ('churn','down')]+[('stress',1),('stress',10)],'three':[('three',i) for i in range(12)]}[mode]
with cf.ThreadPoolExecutor(4 if mode!='clock' else 6) as pool:
 for group in ([tests] if mode=='clock' else [tests[:1],tests[1:]]):
  rows=list(pool.map(attempt,[(case,s,i) for case,i in group for s in ('base','head')]))
  print('TOTAL',collections.Counter(rows),flush=True)
  if rows.count('error')==len(rows):sys.exit(1)
