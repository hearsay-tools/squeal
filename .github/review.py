import os,sys,shutil,json,subprocess as sp,time,tempfile,threading,traceback,sqlite3
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=src/'plugins/pi/dist/cli/squeal.mjs'
now=time.monotonic
prog=['node','--disable-warning=ExperimentalWarning',stable] if wh=='stable' else [native]
TEST="""import test from 'node:test';import fs from 'node:fs';test('works',async()=>{const v=globalThis.v??0;fs.appendFileSync('../ran',String(v));if(v===3&&fs.existsSync('../hold'))await new Promise(r=>setTimeout(r,1500));if(v!==1&&v!==3)throw Error('wrong '+v)});"""
def put(f,n):
 tmp=f.with_suffix('.next');tmp.write_text(f'globalThis.v={n};');tmp.replace(f)
class Case:
 def __init__(self,k,body=TEST,settings=None):
  self.k=k;self.h=h=P(tempfile.mkdtemp(dir=T,prefix='s'))
  self.e={'HOME':str(h),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1'}
  for key,d in dict(TMPDIR='t',XDG_RUNTIME_DIR='r',XDG_CONFIG_HOME='cfg',XDG_CACHE_HOME='c',XDG_STATE_HOME='state',XDG_DATA_HOME='data').items():
   self.e[key]=str(h/d);(h/d).mkdir(mode=0o700)
  self.repo=p=h/'a/repo';p.mkdir(parents=True);self.db=p/'.git/squeal/store.sqlite';self.ran=h/'a/ran';self.name='a.test.mjs';self.opts=''
  (p/'node_modules').mkdir();(p/'.gitignore').write_text('node_modules/\n');(p/'squeal.config.json').write_text(json.dumps(settings or {'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False}}));(p/self.name).write_text(body)
  self.git('init','-q');self.commit()
 def git(self,*a):sp.run(['git',*a],cwd=self.repo,env=self.e,check=True)
 def commit(self):self.git('add','-A');self.git('-c','user.name=Review','-c','user.email=test@example.org','commit','-qm','setup')
 def rows(self):
  if not self.db.exists():return 'no db'
  try:
   with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True) as db:
    return [db.execute(q).fetchall() for q in ['select path,substr(key,1,10),pending from test_file_keys','select substr(key,1,10),outcome from results']]
  except Exception as x:return str(x)
 def cli(self,label,*a,empty=False):
  env=self.e.copy();
  if self.opts and not empty:env['NODE_OPTIONS']=self.opts
  x=sp.run([*prog,*a],cwd=self.repo,env=env,capture_output=True,timeout=22)
  out=x.stdout.decode(errors='replace');err=x.stderr.decode(errors='replace');msg=(out[:150],err[-300:]);
  try:
   d=json.loads(out);sel=d['selection'];msg=(sel.get('result'),sel.get('reason'),str(d.get('failedRunners'))[:140])
  except Exception:pass
  print('ROW',wh,self.k,label,x.returncode,msg,'ran',self.ran.read_text() if self.ran.exists() else '-',self.rows(),flush=True)
  return x.returncode
 def status(self,label,empty=False):return self.cli(label,'status','--wait','6500','--json',self.name,empty=empty)
 def start(self):return self.cli('start','start')
 def stop(self):return self.cli('stop','stop',empty=True)
 def run(self):return self.cli('run','run','--all','--wait','8000')
old=T/'stable/plugins/pi/dist/cli/squeal.mjs';host=src/'plugins/claude-code/dist/cli/squeal.mjs'
TS=['node','--disable-warning=ExperimentalWarning',old]
RS=[native]
def sql(c,stmt,*args):
 with sqlite3.connect(f'file:{c.db}?mode=ro',uri=True) as db:return db.execute(stmt,args).fetchall()
def state(c,tag):
 print('STATE',wh,c.k,tag,'outside',sql(c,"select path,substr(hash,1,9) from file_hashes where path like '../%' or path='' or path like '/%'"),'revisions',sql(c,'select number,changes from revisions order by number desc limit 2'),'pending',sql(c,'select pending,count(*) from test_file_keys group by pending'),'runs',sql(c,'select end_state,count(*) from runs group by end_state'))
def seed(k,body=TEST):
 global prog
 c=Case(k,body);p=(c.h if k=='deep' else c.repo.parent)/'boot.cjs';put(p,1);c.opts=f'--require={p}'
 if 'mixed' in k:(c.repo/'dep.mjs').write_text('export default 1;');c.commit()
 prog=TS;c.start();assert c.status('stable')==0
 return c,p
def nativecheck(c,tag='native'):
 global prog
 prog=RS
 try:
  x=c.start();a=c.status(tag)
  if x==0:
   b=c.cli('force','run','--force','--all','--wait','11000');d=c.status('after-force');print('VERIFY',wh,c.k,tag,a,b,d)
 finally:c.stop()
 state(c,'post-native')
MIX="""import test from 'node:test';import fs from 'node:fs';import dep from './dep.mjs';test('works',async()=>{const v=globalThis.v??0;fs.appendFileSync('../ran',String(v)+':'+dep+',');if(v===3&&fs.existsSync('../hold'))await new Promise(r=>setTimeout(r,29000));if(dep!==1)throw Error('wrong dep '+dep)});"""
def handover(k):
 global prog
 slow=TEST.replace('1500','29000').replace('v!==1&&v!==3','v!==1')
 c,p=seed(k,MIX if 'mixed' in k else (slow if 'waiting' in k else TEST))
 if k.startswith('waiting'):
  (c.repo.parent/'hold').touch()
  put(p,3)
  if 'mixed' in k:(c.repo/'dep.mjs').write_text('export default 2;')
  c.cli('short-wait','status','--wait','950','--json',c.name)
  state(c,'pre-stop')
 c.stop();state(c,'pre-native')
 if k=='without':c.opts=''
 if k in ['offline','offline-same-adapter','deep']:put(p,2)
 if k=='mixed-offline':put(p,3);(c.repo/'dep.mjs').write_text('export default 2;');p.write_text('globalThis.v=1; // changed')
 if k=='removed':p.rename(p.with_suffix('.saved'))
 if k.endswith('same-adapter'):c.e['SQUEAL_RUNNER_HOST']=str(old)
 if 'waiting' in k:
  (c.repo.parent/'hold').rename(c.repo.parent/'release')
  # Test waits only on the stable side. Native starts after the stable daemon has stopped.
 nativecheck(c)
 if k=='removed' and wh=='head':put(p,2);nativecheck(c,'restored-bad')
for k in ['same','without','offline','offline-same-adapter','deep','removed','waiting','waiting-mixed','mixed-offline','waiting-mixed-same-adapter']:
 try:handover(k)
 except Exception:traceback.print_exc()
