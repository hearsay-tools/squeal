import os,subprocess as sp,sqlite3,tempfile,json,time,traceback,signal
from pathlib import Path
from time import sleep,monotonic
from concurrent.futures import ThreadPoolExecutor
cwd=Path.cwd()
exe=cwd/'rust/target/debug/squeal'
vitest=cwd/'node_modules/vitest/vitest.mjs'
test='x.test.mjs'
body='''import {it,expect} from 'vitest';import fs from 'node:fs';
it('row1223',async()=>{
 let h=process.env.HOME,log=s=>fs.appendFileSync(h+'/events', Date.now()+' '+process.cwd().split('/').pop()+' '+s+' '+process.pid+'\\n');
 if(!fs.existsSync(h+'/plain')){
   log('start');
   for(let i=0;i<140&&!fs.existsSync(h+'/release');i++) await new Promise(r=>setTimeout(r,25));
   log('end');
 }
 expect(1).toBe(NUMBER)
});'''
class Case:
 def __init__(self,name,n):
  self.name=name; h=self.h=Path(tempfile.mkdtemp(dir=os.environ['TMPDIR'])); self.env={'HOME':str(h),'PATH':os.environ['PATH'],'XDG_RUNTIME_DIR':str(h),'TMPDIR':str(h),'GIT_NO_REPLACE_OBJECTS':'1'}
  self.roots=[h/r for r in 'abc'[:n]]; a=self.roots[0]; a.mkdir();self.db=a/'.git/squeal/store.sqlite';
  self.git('init','-q')
  config={'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False}}
  if name=='manual': config['checks']=[{'name':'manual-test','runner':'vitest','at':'manual','tests':[test]}]
  (a/'squeal.config.json').write_text(json.dumps(config)); (a/'.gitignore').write_text('node_modules/\n');(a/'package.json').write_text('{"type":"module"}')
  (a/'vitest.config.mjs').write_text("export default {test:{cache:false,isolate:false,include:['*.test.mjs']}};")
  (a/test).write_text(body.replace('NUMBER','2' if name=='fail' else '1'))
  self.git('add','.');self.git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','case')
  for b in self.roots[1:]: self.git('worktree','add','-q','--detach',b)
  for r in self.roots:
   (r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to(vitest.parent)
   res=self.cmd(r,'start');assert res.returncode==0,res
  for _ in range(300):
   if self.sql('select count(key),count(distinct key) from test_file_keys')==[(n,1)]:break
   sleep(.05)
  print('CASE',name,n,self.state()); assert self.sql('select count(key),count(distinct key) from test_file_keys')==[(n,1)]
 def git(self,*args):sp.run(['git',*args],cwd=self.roots[0],env=self.env,check=True)
 def cmd(self,r,*args,data=None):return sp.run([exe,*args],input=data,cwd=r,env=self.env,text=True,capture_output=True,timeout=30)
 def hook(self,r,event,name):
  z=self.cmd(r,'hook','claude-code',name,data=json.dumps(dict(session_id='test'+r.name,cwd=str(r),hook_event_name=event,source='startup',prompt='go on')));return z.stdout
 def sql(self,s):
  with sqlite3.connect(self.db,timeout=3) as db:return db.execute(s).fetchall()
 def state(self):return [self.sql('select count(*),count(distinct key),pending from test_file_keys group by pending'),self.sql('select count(*) from runs'),self.sql("select count(*) from meta where key like 'dev.results.%'"),self.events()]
 def events(self):return (self.h/'events').read_text().splitlines() if (self.h/'events').exists() else []
 def ask(self,r,ms=12000,named=True):
  start=monotonic();z=self.cmd(r,'status','--json',f'--wait={ms}',*([test] if named else []));j=json.loads(z.stdout);s=j.get('selection',j.get('wait',{}));print('wait',r.name,z.returncode,round(monotonic()-start,3),s.get('outcome'),s.get('reason'),s.get('waitedMs'),s.get('asked'),s.get('testFiles'),z.stderr[-240:].strip());return z.returncode
 def release(self): (self.h/'release').touch()
 def plain(self,r):
  (self.h/'plain').touch();z=sp.run(['node',vitest,'run',test],cwd=r,env=self.env,text=True,capture_output=True,timeout=15);print('plain',r.name,z.returncode,[k for k in z.stdout.splitlines() if 'Tests ' in k]);return z.returncode
 def close(self):
  self.release()
  for r in reversed(self.roots):
   if r.exists():self.cmd(r,'stop')
 def run(self,pool):
  a,b,*rest=self.roots; name=self.name; roots=self.roots
  if name=='removed':a,b=b,a
  if name in ['seq','fail','manual','proof','pathless']:
   self.release()
   if name=='fail':
    for r in roots:self.hook(r,'SessionStart','session-start');self.hook(r,'UserPromptSubmit','user-prompt-submit')
   codes=[self.ask(a,named=name!='pathless')]
   if name=='proof':print('proof removed',self.sql("delete from meta where key like 'dev.results.%' returning 1"),self.sql("update runs set test_files=json_remove(test_files,'$[0].sets') returning test_files"))
   for r in roots[1:]:codes.append(self.ask(r,named=name!='pathless'))
   if name=='fail':
    for r in roots:
     texts=[self.hook(r,'UserPromptSubmit','user-prompt-submit') for _ in range(2)]; print('hook',r.name,['FAIL' in x for x in texts], [x[:250] for x in texts])
  elif name in ['sim','writer','deadline']:
   db=sqlite3.connect(self.db)
   if name!='sim':db.execute('begin immediate')
   fut=[pool.submit(self.ask,r,550 if name=='deadline' else 12000) for r in roots]
   sleep(1.0 if name=='deadline' else .45);db.rollback();db.close();sleep(.85)
   print('before release', [f.done() for f in fut],self.state());self.release();codes=[f.result() for f in fut]
  else:
   if name=='lost':
    p=sp.Popen([exe,'status','--json','--wait=7000',test],cwd=a,env=self.env,text=True,stdout=sp.PIPE,stderr=sp.PIPE)
    fa=pool.submit(p.wait)
   else:fa=pool.submit(self.ask,a,7000)
   for _ in range(240):
    if self.events():break
    sleep(.025)
   assert self.events(),self.state()
   fb=pool.submit(self.ask,b,7000);sleep(.45);print('before action',fb.done(),self.state())
   if name=='edit':(b/test).write_text(body.replace('NUMBER','2'));sleep(.65)
   if name=='lost':p.terminate()
   if name=='stop':print('stop',self.cmd(a,'stop').returncode)
   if name=='removed':a.rename(self.h/'gone')
   if name=='crash':
    pid=int(self.events()[0].split()[-1]);assert Path(f'/proc/{pid}/cwd').resolve()==a;os.kill(pid,signal.SIGKILL)
   if name=='killed':
    pids=[]
    for path in Path('/proc').glob('[0-9]*/cmdline'):
     try:argv=path.read_bytes().split(b'\0')
     except OSError:continue
     if b'--serve-live-inherited' in argv and bytes(a/'.git') in argv and (path.parent/'exe').resolve()==exe:pids.append(int(path.parent.name))
    print('daemons',len(pids));assert len(pids)==1;os.kill(pids[0],signal.SIGKILL)
   self.release();codes=[fa.result(),fb.result()]
  if name=='removed':(self.h/'gone').rename(a)
  print('closed',codes,self.state());print('oracle',[(r.name,self.plain(r)) for r in roots if r.exists()]);
errors=0
with ThreadPoolExecutor(4) as pool:
 for name,n in [('sim',2),('sim',3),('writer',3),('seq',2),('seq',3),('fail',3),('edit',2),('proof',2),('manual',2),('pathless',2),('deadline',2),('stop',2),('removed',2),('crash',2),('killed',2),('lost',2)]:
  c=None
  try:c=Case(name,n);c.run(pool)
  except Exception:traceback.print_exc();errors+=1
  finally:
   if c:c.close()
assert not errors,errors
