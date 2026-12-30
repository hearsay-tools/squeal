import os,sys,shutil,json,subprocess as sp,time,tempfile,threading,traceback,sqlite3
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=src/'plugins/pi/dist/cli/squeal.mjs'
now=time.monotonic
prog=['node','--disable-warning=ExperimentalWarning',stable] if wh=='stable' else [native]
TEST="""import test from 'node:test';import fs from 'node:fs';test('works',async()=>{const v=globalThis.v??0;fs.appendFileSync('../ran',String(v));if(v===3)await new Promise(r=>setTimeout(r,1500));if(v!==1&&v!==3)throw Error('wrong '+v)});"""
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
  shutil.copytree(T/'py',r/'.venv',symlinks=True);c.name='test_a.py';p.rename(r/c.name);(r/c.name).write_text('def test_a():\n    assert True\n');cfg['pytest']=[{'name':'py','include':['test_*.py'],'python':'.venv/bin/python'}];(r/'.gitignore').write_text('node_modules/\n.venv/\n__pycache__/\n.pytest_cache/\n');c.e['PATH']=str(T/'py/bin')+':'+c.e['PATH']
 (r/'squeal.config.json').write_text(json.dumps(cfg));c.commit();return c
for k in ['preload','pytest','fresh-old']:
 c=fixture(k if k!='fresh-old' else 'preload');c.k=k
 if k=='preload':
  prog=['node','--disable-warning=ExperimentalWarning',old];c.start();c.status('stable');c.stop()
  with sqlite3.connect(f'file:{c.db}?mode=ro',uri=True) as db:
   for name, in db.execute("select name from sqlite_master where type='table'"):
    if not name.replace('_','').isalnum():continue
    for row in db.execute('select * from "'+name+'"'):
     if '../boot.cjs' in str(row):print('STORED',name,[str(x)[:150] for x in row if '../boot.cjs' in str(x)])
 if k=='fresh-old':
  if wh=='base':continue
  c.e['SQUEAL_RUNNER_HOST']=str(old)
 prog=[native];c.start();c.status('first-native');c.stop()
 if k=='preload':
  c.opts='';c.start();c.status('no-env');c.stop()
