# plant.py <squeal> <label> <names per test, 0 none>: 8 worktrees of one clone, 1,739 node:test files; memory at rest and processor time with and without a planted record
import json,os,random,shutil,sqlite3,subprocess as sp,sys,tempfile,time
SQ,L,K=sys.argv[1],sys.argv[2],int(sys.argv[3]);T=os.environ['TMPDIR'];H=tempfile.mkdtemp(prefix='p-',dir=T);P=H+"/repo";N,WT=1739,int(os.environ.get('WT','8'));random.seed(1)
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a,cwd=P:sp.run(a,cwd=cwd,env=env,capture_output=True,text=True)
def put(n,t,r=P):
 os.makedirs(os.path.dirname(r+'/'+n),exist_ok=True);open(r+'/'+n,'w').write(t)
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
for i in range(N//20+1):put(f'src/m{i}.mjs','export const v=0;\n')
for i in range(N):put(f't/z{i:05}.test.mjs',f"import test from 'node:test';import{{v}}from'../src/m{i//20}.mjs';test('x',()=>v);")
for j in range(1340):put(f'pkg{j%9}/src/part{j}/workers/main.ts','')
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
W=[P]
for i in range(1,WT):run('git','worktree','add','-q','--detach',f'{H}/w{i}');W.append(f'{H}/w{i}')
TK=os.sysconf('SC_CLK_TCK')
def count():
 v=dict(sqlite3.connect('file:'+store()+'?mode=ro',uri=True).execute("select key,value from meta where key='observed.app'")).get('observed.app','{}');return sum(map(len,json.loads(v).values())),len(v)>>20
def daemon():
 out=[]
 for p in os.listdir('/proc'):
  try:
   if p.isdigit() and ('--serve-live' in(c:=open(f'/proc/{p}/cmdline').read()) or 'daemon' in c) and H in c+open(f'/proc/{p}/environ').read():out.append(p)
  except OSError:pass
 return out
def cpu(ps):return sum(map(cpu1,ps))
def cpu1(p):f=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split();return(int(f[11])+int(f[12]))/TK
def rss(ps):return sum(map(rss1,ps))
def rss1(p):return int([l for l in open(f'/proc/{p}/status') if 'RssAnon' in l][0].split()[1])/1024
def quiet(p):
 b=time.time();a=cpu(p);n=0
 while n<4 and time.time()-b<60:
  time.sleep(.5);c=cpu(p);n=n+1 if c-a<.03 else 0;a=c
 return a
store=lambda:sp.run(['find',P+'/.git','-name','store.sqlite'],capture_output=True,text=True).stdout.split()[0]
try:
 for w in W:run(SQ,'start',cwd=w)
 r=run(SQ,'status','--wait','60000','t/z00000.test.mjs');quiet(daemon());[run(SQ,'stop',cwd=w) for w in W];time.sleep(1)
 db=sqlite3.connect(store());print([ (k,len(v)) for k,v in db.execute("select key,value from meta where key glob 'observed*'")],r.stdout[:80])
 if K:
  gone=[f'pkg{j%9}/tmp/r{random.getrandbits(48):012x}/deep/m.mjs{e}' for j in range(2550) for e in('','.ts','.js','/index.js','/index.ts','.json','.mjs','.tsx')]
  lost=[f'pkg{j%9}/src/part{j}/workers/index{e}' for j in range(135) for e in('','.js','.ts','.mjs','/index.js','/index.ts','.json','.tsx')]
  here=[f'pkg{j%9}/src/part{j}/workers/main.ts' for j in range(1340)]
  G,LO,HE=map(int,os.environ.get('MIX','303,177,130').split(','))
  v=json.dumps({f't/z{i:05}.test.mjs':sorted(random.sample(gone,G)+random.sample(lost,LO)+random.sample(here,HE)) for i in range(N)},separators=(',',':'))
  db.execute("insert or replace into meta(key,value) values('observed.app',?)",(v,));db.commit();print('planted',N*(G+LO+HE),'names',len(v)>>20,'MB')

 R=int(os.environ.get('ROOTS','0'));cols=[c[1] for c in db.execute('pragma table_info(worktrees)')];row=dict(zip(cols,db.execute('select * from worktrees limit 1').fetchone()))
 for i in range(R):
  d=f'{H}/f{i}'
  for j in range(1340):os.makedirs(f'{d}/pkg{j%9}/src/part{j}/workers',exist_ok=True)
  r=dict(row,id='f'*30+f'{i:02}',root=d);db.execute('insert into worktrees(%s) values(%s)'%(','.join(cols),','.join('?'*len(cols))),[r[c] for c in cols])
 db.commit();db.close()

 OLD=SQ;SQ=os.environ.get('NEW',SQ);ST=store();shutil.copy(ST,H+'/plan.sqlite')
 import threading,hashlib,signal
 def reset():
  for e in('-wal','-shm'):
   if os.path.exists(ST+e):os.truncate(ST+e,0)
  shutil.copy(H+'/plan.sqlite',ST)
 def hook(ev,**k):
  m=dict(session_id='s-1',cwd=P,transcript_path=H+'/tr.jsonl',permission_mode='default',**k);a=time.time();r=sp.run([SQ,'hook','claude-code',ev],cwd=P,env=dict(env,CLAUDE_PROJECT_DIR=P),input=json.dumps(m),capture_output=True,text=True);return round(time.time()-a,3),r.returncode,r.stdout[:160],r.stderr[:160]
 def state():
  c=sqlite3.connect('file:'+ST+'?mode=ro',uri=True);v=c.execute("select value from meta where key='observed.app'").fetchone()[0];m=c.execute("select 1 from meta where key='dev.upgrade.032-1418'").fetchone() is not None;ok=c.execute('pragma quick_check').fetchone()[0];c.close();return hashlib.sha1(v.encode()).hexdigest()[:8],len(v)>>20,m,ok
 def end():
  for p in daemon():
   try:os.kill(int(p),signal.SIGKILL)
   except OSError:pass
  while daemon():time.sleep(.02)
 open(H+'/tr.jsonl','w').close();before=state()
 for r in range(int(os.environ.get('R','3'))):
  reset();out=[];done=threading.Event();t0=time.time()
  def more():
   while not done.is_set():
    a=time.time()-t0;out.append((round(a,2),)+hook('post-tool-batch',hook_event_name='PostToolBatch',tool_calls=[dict(tool_name='Edit',tool_input=dict(file_path=P+'/src/m0.mjs'),tool_use_id='t1')]));time.sleep(.05)
  first=hook('session-start',hook_event_name='SessionStart',source='startup')
  th=threading.Thread(target=more);th.start();run(SQ,'status','--wait','60000','t/z00000.test.mjs');ready=time.time()-t0;done.set();th.join()
  h=sorted(x[1] for x in out);print(f'{L} SessionStart hook {first}; edit hooks meanwhile: {len(h)}, median {h[len(h)//2]}, longest {h[-1]} s, codes {set(x[2] for x in out)}, stderr {set(x[4] for x in out)}; first answer of a status after {ready:.1f} s; store {state()}',flush=True)
  run(SQ,'stop')
  if r==0:
   for z in('second','third'):
    b=time.time();run(SQ,'start');a=time.time()-b;c=quiet(daemon());print(f'{L} {z} start: first answer {a:.2f} s, processor time until quiet {c:.1f} s, store {state()}',flush=True);run(SQ,'stop')
 K=int(os.environ.get('KILLS','0'));seen={};full=None
 for k in range(K):
  reset();q=sp.Popen([SQ,'start'],cwd=P,env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL);time.sleep(.05+random.random()*1.6);end();q.kill();q.wait();end();x=state();seen[x]=seen.get(x,0)+1
  run(SQ,'start');run(SQ,'stop');y=state();full=full or y
  if y!=full or x[3]!='ok':print('DIFFERENT',k,x,y)
 if K:print(f'{L} killed at {K} moments; planted {before}; the store right after the kill: {seen}; after the next start always {full}',flush=True)
finally:
 SQ=SQ
 for w in W:run(SQ,"stop",cwd=w)
 for d,_,fs in os.walk(H):
  for f in fs:
   if "log" in f or "log" in d:
    for l in open(d+"/"+f,errors="replace"):
     if "shared replay" in l or "PROBE" in l:print(l.strip()[-300:])
 shutil.rmtree(H,ignore_errors=True)
