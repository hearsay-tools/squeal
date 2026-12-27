import threading
import os,sys,json,time,subprocess as sp,pathlib as P,tempfile,hashlib,signal,concurrent.futures,traceback,shutil
W=P.Path.cwd(); OUT=W/'evidence';OUT.mkdir(exist_ok=True)
PRINT_LOCK=threading.Lock()
def emit(**x):
 with PRINT_LOCK:print(json.dumps(x),flush=True)
def run(a,cwd=None,env=None,timeout=70):
 t=time.monotonic()
 try:
  r=sp.run([str(s) for s in a],cwd=cwd,env=env,text=True,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout)
  return dict(code=r.returncode,out=r.stdout,err=r.stderr,ms=round(1000*(time.monotonic()-t)))
 except sp.TimeoutExpired as e:return dict(code=124,out=str(e.stdout),err=str(e.stderr),ms=round(1000*(time.monotonic()-t)))
def ident(p):return hashlib.sha256(str(p.resolve()).encode()).hexdigest()[:16]
def assertok(r):
 if r['code']!=0:raise Exception(r)
 return r
class Fixture:
 def __init__(self,tag,n=2,files=50):
  self.tag=tag;self.d=P.Path(tempfile.mkdtemp(prefix='retry-review-',dir='/tmp'));self.home=self.d/'home';self.home.mkdir(mode=0o700);self.roots=[self.d/f'w{i}' for i in range(n)];self.root=self.roots[0];self.root.mkdir();self.tags=[tag]*n;self.calls=[];self.holds=[]
  self.env={'PATH':os.environ['PATH'],'HOME':str(self.home),'TMPDIR':str(self.home),'XDG_RUNTIME_DIR':str(self.home),'GIT_NO_REPLACE_OBJECTS':'1','CI':'1'}
  for p,s in {'.gitignore':'node_modules/\n','package.json':'{"type":"module"}','squeal.config.json':json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'interrupt':{'onRegression':False}})}.items():(self.root/p).write_text(s)
  for k in range(files):
   code="import test from 'node:test';import fs from 'node:fs';import assert from 'node:assert/strict';\n"
   code+=f"if(process.env.REVIEW_PLAIN!=='1')fs.appendFileSync('../executions',JSON.stringify({{cwd:process.cwd(),file:'t{k}.test.mjs',at:Date.now()}})+'\\n');\n"
   code+="if(fs.existsSync('../delay'))Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,5000);\n"
   code+="test('value',()=>assert(fs.existsSync('../gate')));\n"
   (self.root/f't{k}.test.mjs').write_text(code)
  self.git(['init','-q']);self.git(['add','.']);self.git(['-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'])
  self.git(['branch','original'])
  (self.root/'branch-note.txt').write_text('alternate branch')
  self.git(['add','.']);self.git(['-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','alternate'])
  self.git(['branch','alternate']);self.git(['checkout','-q','original'])
  for p in self.roots[1:]:assertok(self.git(['worktree','add','-q','--detach',str(p)]))
  for p in self.roots:(p/'node_modules').mkdir(exist_ok=True)
  self.db=self.root/'.git/squeal/store.sqlite'
 def git(self,a,i=0):return run(['git']+a,self.roots[i],self.env)
 def command(self,i,a,tag=None):
  tag=tag or self.tags[i];env=dict(self.env)
  if tag in ['head','base']:
   tree=W/('candidate' if tag=='head' else 'base');tree=tree if tree.exists() else W
   env['SQUEAL_RUNNER_HOST']=str(tree/'plugins/claude-code/dist/cli/squeal.mjs');exe=[W/'bins'/tag/'squeal']
  elif tag=='beta':
   exe=[next((W/'bins/beta').rglob('bin/squeal'))];env['SQUEAL_RUNNER_HOST']=str(exe[0].parent.parent/'dist/cli/runner-host.mjs')
  else:exe=['node','--disable-warning=ExperimentalWarning',W/'bins/stable/dist/cli/squeal.mjs']
  return [str(v) for v in exe]+a,env
 def cli(self,i,a,tag=None,timeout=70):
  cmd,env=self.command(i,a,tag);r=run(cmd,self.roots[i],env,timeout);self.calls.append(dict(i=i,tag=tag or self.tags[i],args=a,**r));return r
 def start(self,i=None):
  for k in (range(len(self.roots)) if i is None else [i]):assertok(self.cli(k,['start']))
  for k in (range(len(self.roots)) if i is None else [i]):self.cli(k,['status','--wait','3000'])
 def rows(self):
  import sqlite3
  if not self.db.exists():return []
  with sqlite3.connect(self.db,timeout=5) as db:
   r=db.execute("select value from meta where key='retries'").fetchone()
   return json.loads(r[0]) if r else []
 def events(self,file=None):
  p=self.d/'executions';r=[json.loads(s) for s in p.read_text().splitlines()] if p.exists() else []
  return [v for v in r if file is None or v['file']==file]
 def owners(self):
  rows=[]
  for p in P.Path('/proc').iterdir():
   try:
    if not p.name.isdigit():continue
    en=(p/'environ').read_bytes().split(b'\0');args=(p/'cmdline').read_bytes().split(b'\0')
    if ('HOME='+str(self.home)).encode() in en and (b'daemon' in args or any(b'--serve-live' in a for a in args)):rows.append(int(p.name))
   except (OSError,ValueError):pass
  return rows
 def hold(self):
  self.release=self.d/'release';self.release.unlink(missing_ok=True)
  for i in range(len(self.roots)):
   marker=self.d/f'held{i}';marker.unlink(missing_ok=True)
   code=f"import pathlib,time;pathlib.Path({str(marker)!r}).touch();\nwhile not pathlib.Path({str(self.release)!r}).exists():time.sleep(.05)"
   args,env=self.command(i,['hold','--','python3','-c',code]);log=open(self.d/f'hold{i}.log','w');p=sp.Popen(args,cwd=self.roots[i],env=env,stdout=log,stderr=log);self.holds.append(p)
   end=time.monotonic()+10
   while not marker.exists() and time.monotonic()<end:
    if 'waiting for a host permit' in (self.d/f'hold{i}.log').read_text():break
    time.sleep(.05)
   if not marker.exists() and 'waiting for a host permit' not in (self.d/f'hold{i}.log').read_text():raise Exception('hold failed '+(self.d/f'hold{i}.log').read_text())
 def unhold(self):
  if hasattr(self,'release'):self.release.touch()
  for p in self.holds:
   try:p.wait(timeout=10)
   except: p.terminate()
  self.holds=[]
 def plain(self,i,file):
  env=dict(self.env,REVIEW_PLAIN='1');return run(['node','--test',file],self.roots[i],env)
 def save(self,name):
  p=OUT/name;p.mkdir(exist_ok=True);(p/'calls.json').write_text(json.dumps(self.calls,indent=2));(p/'rows.json').write_text(json.dumps(self.rows(),indent=2));(p/'events.json').write_text(json.dumps(self.events(),indent=2))
  for f in self.root.glob('.git/squeal/*.log'):shutil.copy2(f,p/f.name)
 def close(self):
  self.unhold()
  for i,p in enumerate(self.roots):
   if p.exists():self.cli(i,['stop','--until-start'],timeout=10)
  for pid in self.owners():
   try:os.kill(pid,signal.SIGCONT);os.kill(pid,signal.SIGTERM)
   except ProcessLookupError:pass

def waitrow(f,id,seconds=25):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  row=next((r for r in f.rows() if r['id']==id),None)
  if row and row.get('end') is not None:return row
  time.sleep(.15)
 return next((r for r in f.rows() if r['id']==id),{})
def apply_event(f,i,file,event,oldids,before):
 if event in ['stop','close']:f.cli(i,['stop','--until-start'])
 elif event=='remove':
  f.cli(i,['stop','--until-start']);assertok(f.git(['worktree','remove','--force',str(f.roots[i])],0 if i else 1))
 elif event=='branch':assertok(f.git(['checkout','-q','--detach','alternate'],i))
 elif event=='edit':
  p=f.roots[i]/file;p.write_text(p.read_text()+'\n// changed after request\n')
 elif event=='kill':
  (f.d/'delay').touch();f.unhold();end=time.monotonic()+15
  while len(f.events(file))==len(before) and time.monotonic()<end:time.sleep(.02)
  emit(type='kill_midrun',tag=f.tag,file=file,seen=f.events(file)[len(before):],pids=oldids)
  for pid in oldids:
   try:os.kill(pid,signal.SIGKILL)
   except ProcessLookupError:pass
  (f.d/'delay').unlink(missing_ok=True)
 if event!='none':
  f.unhold()
  if event=='kill':f.start()

def reopen(f,i,event):
 if event in ['stop','close']:f.start(i)
 if event=='remove':
  assertok(f.git(['worktree','add','-q','--detach',str(f.roots[i])],0 if i else 1));(f.roots[i]/'node_modules').mkdir(exist_ok=True);f.start(i)

def retry(f,i,k,event='none'):
 file=f't{k}.test.mjs';before=f.events(file);prior={r['id'] for r in f.rows()};oldids=f.owners()
 if event!='none':f.hold()
 ask=f.cli(i,['retry',file,'--reason','environment'])
 rows=[r for r in f.rows() if r['id'] not in prior];rid=rows[-1]['id'] if rows else None
 apply_event(f,i,file,event,oldids,before)
 row=waitrow(f,rid) if rid else {}
 after=f.events(file)[len(before):];at=i if f.roots[i].exists() else 0
 status=f.cli(at,['status','--wait','3000',file]);second=f.cli(at,['retry',file,'--reason','environment']);plain=f.plain(at,file)
 result=dict(type='retry',tag=f.tag,n=len(f.roots),i=i,k=k,event=event,ask=ask,newrows=rows,end=row,executions=after,status=status,second=second,plain=plain,expectedOwner=ident(f.roots[i]),ownerPath=str(f.roots[i]))
 emit(**result);reopen(f,i,event)
 return result

def A(tag,smoke=False):
 for n in ([2] if smoke else [2,4]):
  f=Fixture(tag,n,6 if smoke else 50)
  try:
   f.start();half=3 if smoke else 25
   for i in range(n):
    r=f.cli(i,['run','tests']+[f't{k}.test.mjs' for k in range(half)]+['--wait','30000']);emit(type='baseline',tag=tag,n=n,i=i,result=r)
    if r['code']!=1:raise Exception('baseline did not fail: '+str(r))
   time.sleep(3)
   (f.d/'gate').touch()
   total=4 if smoke else 50
   for k in range(total):
    event='none'
    if not smoke and n==4 and k<25:event=['stop','remove','branch','edit','kill'][k%5]
    retry(f,1+k%(n-1),k,event)
   f.save(f'A-{tag}-{n}')
  finally:f.close()

def B():
 f=Fixture('head',2,24);f.tags=['head','beta']
 try:
  f.start()
  emit(type='versions',values={t:f.cli(0,['--version'],t) for t in ['head','base','beta','stable']})
  for i in [0,1]:
   r=f.cli(i,['run','tests']+[f't{k}.test.mjs' for k in range(20)]+['--wait','30000']);emit(type='B-baseline',i=i,result=r)
   if r['code']!=1:raise Exception('B baseline did not fail: '+str(r))
  time.sleep(3)
  (f.d/'gate').touch()
  for k in range(20):retry(f,k%2,k)
  for i in [0,1]:f.cli(i,['stop','--until-start'])
  f.tags=['beta','beta'];f.start();emit(type='rollback-beta',status=f.cli(0,['status','--wait','3000']),retry=f.cli(0,['retry','t20.test.mjs','--reason','environment']))
  time.sleep(3);f.save('B-beta')
  for i in [0,1]:f.cli(i,['stop','--until-start'])
  f.tags=['stable','head'];f.start();emit(type='stable-beside',status=[f.cli(i,['status','--wait','3000']) for i in [0,1]],retry=f.cli(0,['retry','t21.test.mjs','--reason','environment']))
  time.sleep(3)
  for i in [0,1]:f.cli(i,['stop','--until-start'])
  f.tags=['stable','stable'];f.start();emit(type='rollback-stable',status=f.cli(0,['status','--wait','3000']),retry=f.cli(0,['retry','t22.test.mjs','--reason','environment']))
  time.sleep(3);f.save('B-final')
 finally:f.close()

def C(tag):
 f=Fixture(tag,2,2)
 try:
  (f.d/'gate').touch();f.start();emit(type='C-prime',tag=tag,result=assertok(f.cli(0,['run','tests','t0.test.mjs','--wait','30000'])))
  def query(x):
   k,rep=x;r=f.cli(1,['status','--wait','30000',f't{k}.test.mjs'],timeout=40);emit(type='C',tag=tag,case='peer-pass' if k==0 else 'never-anywhere',rep=rep,**r)
  with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:list(pool.map(query,[(k,r) for k in [0,1] for r in range(20)]))
  f.save('C-'+tag)
 finally:f.close()

for p in (W/'bins').rglob('squeal'):
 if p.is_file():p.chmod(0o755)
mode=os.environ.get('MODE','smoke');emit(type='start',mode=mode)
phases=[('smoke-head',lambda:A('head',True)),('smoke-base',lambda:A('base',True))] if mode=='smoke' else [('A-head',lambda:A('head')),('A-base',lambda:A('base')),('B',B)]+[('C-'+tag,lambda tag=tag:C(tag)) for tag in ['stable','base','head']]
errors=0
for name,fn in phases:
 try:fn();emit(type='phase_done',phase=name)
 except Exception as e:errors+=1;emit(type='phase_error',phase=name,error=str(e),traceback=traceback.format_exc())
emit(type='finished',errors=errors)
if errors:sys.exit(1)
