import os,sys,shutil,json,subprocess as sp,time,tempfile,threading,traceback,sqlite3
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=src/'plugins/pi/dist/cli/squeal.mjs'
now=time.monotonic
prog=['node','--disable-warning=ExperimentalWarning',stable] if wh=='stable' else [native]
print('SOURCES',[(q,sp.check_output([T/q/'squeal','--version']).decode().strip()) for q in ['base','head']])
TEST="""import test from 'node:test';import fs from 'node:fs';test('works',async()=>{const v=globalThis.v??0;fs.appendFileSync('../ran',String(v));if(v===3)await new Promise(r=>setTimeout(r,1500));if(v!==1&&v!==3)throw Error('wrong '+v)});"""
def put(f,n):
 tmp=f.with_suffix('.next');tmp.write_text(f'globalThis.v={n};');tmp.replace(f)
class Case:
 def __init__(self,k,body=TEST,settings=None):
  self.k=k;self.h=h=P(tempfile.mkdtemp(dir=T,prefix='s'))
  self.e={'HOME':str(h),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1'}
  if wh!='stable':self.e['SQUEAL_RUNNER_HOST']=str(host)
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
    return [db.execute(q).fetchall() for q in ['select path,key,pending from test_file_keys','select substr(key,1,10),outcome from results']]
  except Exception as x:return str(x)
 def cli(self,label,*a,empty=False):
  env=self.e.copy();
  if self.opts and not empty:env['NODE_OPTIONS']=self.opts
  x=sp.run([*prog,*a],cwd=self.repo,env=env,capture_output=True,timeout=22)
  out=x.stdout.decode(errors='replace');err=x.stderr.decode(errors='replace');msg=(out[:750],err[-300:]);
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
def remote(plan):
 c=Case('remote-'+plan);h=c.h;p=c.repo.parent/'boot.cjs';put(p,2);c.opts=f'--require={p}';c.e.pop('XDG_CONFIG_HOME');c.e.pop('XDG_CACHE_HOME');c.e['PATH']=str(h)+':'+c.e['PATH']
 cfg=h/'.config/squeal/pools.json';cfg.parent.mkdir(parents=True);cfg.write_text(json.dumps({'repositories':{str(c.repo):{'target':'fake','start':'on-demand','runners':['node-test'],'lanes':'all','planning':plan,'whenLost':'not-run','diskCheck':{'enabled':False}}}}))
 # Local test transport as in daemon/remote.rs, with the other shell's own preload.
 ssh=h/'ssh';ssh.write_text('''#!/usr/bin/env python3
import os,sys,shlex,pathlib
P=pathlib.Path;h=P(__file__).parent;there=h/'there';there.mkdir(exist_ok=True);os.environ['HOME']=str(there);os.environ.pop('NODE_OPTIONS',None);os.chdir(there)
cmd=sys.argv[-1];a=shlex.split(cmd)
if 'runner-host' in a:
 root=P(a[a.index('runner-host')+1]).resolve();assert root.is_relative_to(h),root
 boot=root.parent/'boot.cjs';boot.parent.mkdir(parents=True,exist_ok=True);boot.write_text('globalThis.v=1;');os.environ['NODE_OPTIONS']='--require='+str(boot)
 (h/'remote-seen').write_text(str(root.parent/'ran'))
os.execv('/bin/sh',['sh','-c',cmd])
''');ssh.chmod(0o700)
 try:
  c.start();c.run();c.status('remote-verdict');c.cli('full','status','--full');c.stop();f=h/'remote-seen';mark=P(f.read_text()) if f.exists() else None
  print('REMOTE',wh,plan,'ran-there',mark.read_text() if mark and mark.exists() else '-', 'launched',bool(mark),'descriptors',descs(c))
  if wh=='base':return
  cfg.rename(h/'pools-aside');c.start();c.status('local-again');c.cli('local-force','run','--all','--force','--wait','8000');c.status('forced-end')
 finally:c.stop()
def descs(c):
 try:
  with sqlite3.connect(f'file:{c.db}?mode=ro',uri=True) as db:return [json.loads(d)['files'] for d, in db.execute('select descriptor from environments')]
 except Exception as x:return str(x)
for wh in ['head','stable','base']:
 prog=['node','--disable-warning=ExperimentalWarning',old] if wh=='stable' else [T/wh/'squeal']
 for plan in ['remote','local']:
  try:remote(plan)
  except Exception:traceback.print_exc()
def fixture(k):
 c=Case(k);r=c.repo;cfg={'coverage':{'enabled':False},'complexity':{'enabled':False}};ms=r/'node_modules';p=r/'a.test.mjs'
 if k in ('node','preload'):
  cfg['nodeTest']=[{'name':'app','include':['*.test.mjs']}]
  if k=='node':p.write_text("import test from 'node:test';test('works',()=>{})")
  else:
   b=r.parent/'boot.cjs';put(b,1);c.opts=f'--require={b}'
 if k=='vitest':
  for n in ('vitest','@vitest'):(ms/n).symlink_to((src/'node_modules'/n).resolve())
  (r/'package.json').write_text('{"type":"module"}');(r/'vitest.config.mjs').write_text("export default {test:{include:['*.test.mjs']}};");p.write_text("import {test} from 'vitest';test('works',()=>{})")
 if k=='jest':
  (ms/'jest').symlink_to((P((T/'jest-home').read_text().strip())/'node_modules/jest').resolve());cfg['jest']=[{'name':'app','config':'jest.config.js'}];(r/'jest.config.js').write_text("module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js']};");(r/'package.json').write_text('{"name":"app","private":true}');c.name='a.test.js';p.rename(r/c.name);(r/c.name).write_text("test('works',()=>{})")
 if k=='pytest':
  c.name='test_a.py';p.rename(r/c.name);(r/c.name).write_text('def test_a():\n    assert True\n');cfg['pytest']=[{'name':'py','include':['test_*.py'],'python':'python'}];(r/'.gitignore').write_text('node_modules/\n__pycache__/\n.pytest_cache/\n');c.e['PATH']=str(T/'py/bin')+':'+c.e['PATH']
 (r/'squeal.config.json').write_text(json.dumps(cfg));c.commit();return c
def exercise(k):
 global prog,wh
 c=fixture(k);ks={}
 for wh in (['stable','head-old','head','stable'] if k=='preload' else ['base','head','stable']):
  c.e.pop('SQUEAL_RUNNER_HOST',None)
  if wh=='stable':prog=['node','--disable-warning=ExperimentalWarning',old]
  else:prog=[T/wh.split('-')[0]/'squeal'];c.e['SQUEAL_RUNNER_HOST']=str(old if wh=='head-old' else host)
  try:
   c.start();x=c.status('lookup');
   if x!=0:c.run();x=c.status('after-run')
   with sqlite3.connect(f'file:{c.db}?mode=ro',uri=True) as db:
    key=db.execute('select key from test_file_keys where path=?',(c.name,)).fetchone();n=db.execute('select count(*) from runs').fetchone();desc=[json.loads(d) for d, in db.execute('select descriptor from environments join worktree_environment_hashes using(hash)')]
    print('KEY',k,wh,x,key,'runs',n,'env',[(d['adapterVersion'],d['files'][:3]) for d in desc]);ks[wh]=key[0] if x==0 and key else None
  except Exception:traceback.print_exc()
  finally:c.stop()
 print('KEYS',k,ks)
for k in ['node','vitest','jest','pytest','preload']:
 try:exercise(k)
 except Exception:traceback.print_exc()
