import os,sys,json,subprocess as sp,tempfile,pathlib,time,sqlite3,traceback,shutil,hashlib
ROOT=pathlib.Path(os.environ['REVIEW_ROOT']).resolve(); OUT=pathlib.Path(os.environ['REVIEW_OUT']); OUT.mkdir(exist_ok=True,parents=True)
NODE=shutil.which('node'); HOST=ROOT/'plugins/claude-code/dist/cli/squeal.mjs'; VITEST=(ROOT/'node_modules/vitest').resolve()
VERSIONS={'candidate':[str(ROOT/'candidate')], 'base':[str(ROOT/'base')], 'stable':[NODE,str(ROOT/'stablebundle/plugins/claude-code/dist/cli/squeal.mjs')]}
RESULT=[]; LIVE=[]
def emit(v):
 RESULT.append(v); print(json.dumps(v),flush=True); (OUT/'observations.json').write_text(json.dumps(RESULT,indent=2))
class Repo:
 def __init__(self,version,config=None,body=None,home=None,root=None):
  self.version=version; self.home=pathlib.Path(home or tempfile.mkdtemp(prefix='r1177-',dir=os.environ['TMPDIR'])); self.root=pathlib.Path(root or self.home/'repo'); self.root.mkdir(exist_ok=True); self.log=[]
  self.env={'PATH':os.environ['PATH'],'HOME':str(self.home),'TMPDIR':str(self.home),'XDG_RUNTIME_DIR':str(self.home),'SQUEAL_RUNNER_HOST':str(HOST),'GIT_NO_REPLACE_OBJECTS':'1'}
  self.git('init','-q'); self.put('package.json','{"type":"module"}'); self.put('.gitignore','node_modules/\n')
  (self.root/'node_modules').mkdir(exist_ok=True); (self.root/'node_modules/vitest').symlink_to(VITEST,target_is_directory=True)
  self.put('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'runner':{'timeoutMs':3000}}))
  self.put('vitest.config.mjs',config or "export default {test:{include:['a.test.mjs'],globalSetup:['./setup.mjs']}};")
  self.put('a.test.mjs',"import {it} from 'vitest';it('real-test',()=>{});")
  self.put('setup.mjs',body or "import fs from 'node:fs';export default function(){fs.appendFileSync('../attempts','x');if(!fs.existsSync('../ready'))throw Error('service-OFFLINE')}")
  self.git('add','.'); self.git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'); LIVE.append(self)
 def git(self,*a):
  return sp.run(['git',*a],cwd=self.root,env=self.env,text=True,capture_output=True,check=True).stdout
 def put(self,p,s):
  f=self.root/p; f.parent.mkdir(exist_ok=True,parents=True); t=f.with_name(f.name+'.new'); t.write_text(s); t.replace(f)
 def cli(self,*a,input=None,timeout=40):
  argv=VERSIONS[self.version]+list(a)
  if self.version=='stable' and a[0]=='hook': argv=[NODE,str(ROOT/'stablebundle/plugins/claude-code/dist'/f'{a[2]}.mjs')]
  at=time.monotonic(); p=sp.run(argv,cwd=self.root,env=self.env,input=input,text=True,capture_output=True,timeout=timeout)
  row={'args':a,'code':p.returncode,'ms':round((time.monotonic()-at)*1000,1),'out':p.stdout,'err':p.stderr}; self.log.append(row); return row
 def hook(self,name='post-tool-batch',session='review'):
  events={'session-start':'SessionStart','user-prompt-submit':'UserPromptSubmit','post-tool-batch':'PostToolBatch','stop':'Stop'}
  return self.cli('hook','claude-code',name,input=json.dumps({'session_id':session,'source':'startup','cwd':str(self.root),'hook_event_name':events[name],'tool_calls':[{'tool_name':'Edit'}]}))
 def begin(self,session='review'):
  self.cli('start'); self.hook('session-start',session); self.hook('user-prompt-submit',session); self.hook(session=session)
 def run(self,force=False): return self.cli('run','--all',*(['--force'] if force else []),'--wait','15000')
 def rows(self,sql):
  try:
   dbpath=self.root/'.git/squeal/store.sqlite'
   if not dbpath.exists(): dbpath=pathlib.Path(self.git('rev-parse','--git-common-dir').strip())/'squeal/store.sqlite'; dbpath=self.root/dbpath
   with sqlite3.connect(str(dbpath),timeout=10) as db: return db.execute(sql).fetchall()
  except Exception as e:return [['ERROR',str(e)]]
 def snapshot(self):
  s=self.cli('status','--full','--json');
  try:status=json.loads(s['out'])
  except:status=s
  return {'status':status,'states':self.rows("SELECT c.project,c.test_path,c.kind,s.outcome,s.validity,s.observed_at FROM known_states s JOIN checks c ON c.id=s.check_id ORDER BY c.project,c.kind,c.test_path"),'transitions':self.rows("SELECT c.project,c.test_path,c.kind,t.to_outcome FROM transitions t JOIN checks c ON c.id=t.check_id ORDER BY t.id"),'keyed':self.rows("SELECT c.project,c.test_path,c.kind,r.outcome FROM results r JOIN checks c ON c.id=r.check_id ORDER BY c.project,c.kind"),'runs':self.rows('SELECT count(*) FROM runs'),'attempts':(self.home/'attempts').read_text() if (self.home/'attempts').exists() else ''}
 def ready(self,on=True):
  f=self.home/'ready'
  if on:f.write_text('yes')
  else:f.unlink(missing_ok=True)
 def close(self):
  try:self.cli('stop',timeout=15)
  except:pass
 def finish(self,case,extra=None):
  emit({'version':self.version,'case':case,'snapshot':self.snapshot(),'log':self.log,'extra':extra}); self.close()

class PyRepo(Repo):
 def __init__(self,v,form="def make(): return ['plug']\npytest_plugins = make()\n",nested=False,container=False,two=False):
  super().__init__(v)
  for n in ['a.test.mjs','setup.mjs','vitest.config.mjs']:(self.root/n).unlink()
  shutil.copytree(os.environ['REVIEW_VENV'],self.root/'.venv',symlinks=True)
  self.put('.gitignore','node_modules/\n.venv/\n__pycache__/\n.pytest_cache/\n')
  self.put('pytest.ini','[pytest]\npythonpath = .\n')
  self.put('tests/test_one.py','def test_one(number): assert number == 42\n')
  self.put('tests/conftest.py' if nested else 'conftest.py',form)
  self.put('plug.py','import pytest\n@pytest.fixture\ndef number(): return 42\n')
  projects=[{'name':'py','include':['tests/test_*.py'],'python':'.venv/bin/python'}]
  config={'pytest':projects,'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
  if two:
   projects[0]['include']=['tests/test_one.py'];projects.append({'name':'other','include':['elsewhere/test_other.py'],'python':'.venv/bin/python'})
   self.put('elsewhere/test_other.py','def test_other(): assert True\n')
  if container:
   projects[0].update({'python':'/usr/local/bin/python3','container':'backend'})
   config['containers']={'backend':{'image':'review1178:local','keyMode':'image-id'}}
   allow=self.home/'.config/squeal/containers.json';allow.parent.mkdir(parents=True,exist_ok=True);allow.write_text(json.dumps({'allow':{str(self.root):{'enabled':True,'targets':['backend']}}}))
  self.put('squeal.config.json',json.dumps(config));self.git('add','.');self.git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','python fixture')
 def key(self):return self.rows('SELECT project,path,key FROM test_file_keys ORDER BY project,path')
 def snap(self,label):return {'label':label,'keys':self.key(),'snapshot':self.snapshot()}
 def edit(self,p,text):
  time.sleep(1.05);self.put(p,text);self.cli('status','--wait','15000','tests/test_one.py');self.hook()

def sequence(v,case):
 r=PyRepo(v,nested=case=='nested',two=case=='two-projects',container=case=='container');r.begin();r.run();r.hook();steps=[r.snap('initial')]
 r.edit('plug.py','import pytest\n@pytest.fixture\ndef number(): return 13\n');steps.append(r.snap('plugin-bad'))
 r.edit('plug.py','import pytest\nfrom helper import VALUE\n@pytest.fixture\ndef number(): return VALUE\n');r.put('helper.py','VALUE=42\n');r.cli('status','--wait','15000','tests/test_one.py');r.hook();steps.append(r.snap('helper-good'))
 r.edit('helper.py','VALUE=13\n');steps.append(r.snap('helper-bad'))
 conf='tests/conftest.py' if case=='nested' else 'conftest.py'
 r.put('alternate.py','import pytest\n@pytest.fixture\ndef number(): return 42\n');r.edit(conf,"names = ['alternate']\npytest_plugins = [n for n in names]\n");steps.append(r.snap('conftest-switch'))
 r.put('choice.txt','plug');r.edit(conf,"from pathlib import Path\npytest_plugins = [Path('choice.txt').read_text().strip()]\n");steps.append(r.snap('input-plug'))
 r.edit('choice.txt','alternate');steps.append(r.snap('input-alternate'))
 r.finish(case,steps)

def raises(v):
 r=PyRepo(v,"def make(): raise ValueError('PLUGIN-LIST-RAISED')\npytest_plugins=make()\n");r.begin();r.run();r.hook();one=r.snap('raises');r.edit('conftest.py',"names=['plug']\npytest_plugins=names\n");r.finish('raises',one)

def forms(v):
 for form in ["names=['plug']\npytest_plugins=names\n","pytest_plugins=['plug'] + []\n","pytest_plugins=[n for n in ['plug']]\n"]:
  r=PyRepo(v,form);r.begin();r.run();r.hook();r.finish('form-'+form)

def oldstore():
 for old in ['base','stable']:
  r=PyRepo(old);r.begin();r.run();before=r.snap('old');r.close();r.version='candidate';r.cli('start');r.run();r.hook();candidate=r.snap('candidate');r.close();r.version=old;r.cli('start');r.run();r.finish('rollback-'+old,[before,candidate,r.snap('rollback')])
try:
 for v in VERSIONS:
  for case in ['root','nested','two-projects']+(['container'] if os.environ.get('REVIEW_CONTAINER')=='1' else []):
   try:sequence(v,case)
   except:emit({'version':v,'case':case,'exception':traceback.format_exc()})
  for fn in [raises,forms]:
   try:fn(v)
   except:emit({'version':v,'case':fn.__name__,'exception':traceback.format_exc()})
 oldstore()
finally:
 for r in LIVE:r.close()
 for h in set(r.home for r in LIVE):shutil.rmtree(h,ignore_errors=True)
