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

def basic(v,case):
 r=Repo(v); r.begin()
 if case=='after-green':r.ready();r.run();r.ready(False);r.close();r.cli('start')
 r.run(); one=r.hook(); r.run(); two=r.hook()
 if case=='unrelated-edit':r.put('unrelated.txt','changed');time.sleep(1);r.hook();r.cli('status','--wait','2000','unrelated.txt')
 if case=='setup-edit':r.put('setup.mjs',"import fs from 'node:fs';export default function(){fs.appendFileSync('../attempts','x')}");r.cli('status','--wait','10000','a.test.mjs')
 elif case=='restart':r.close();r.ready();r.cli('start');r.run()
 else:r.ready();r.run(force=True)
 three=r.hook()
 if case=='intermittent':r.ready(False);r.close();r.cli('start');r.run(force=True);r.hook();r.ready();r.run(force=True);r.hook()
 r.hook();r.finish(case,{'first':one,'repeat':two,'recovery':three})

def multi(v,case):
 config="export default {test:{projects:[{test:{name:'broken',include:['a.test.mjs'],globalSetup:['./setup.mjs']}},{test:{name:'healthy',include:['b.test.mjs']}}]}};"
 if case=='workspace':config="export default {test:{globalSetup:['./setup.mjs'],projects:[{test:{name:'a',include:['a.test.mjs']}},{test:{name:'b',include:['b.test.mjs']}}]}};"
 r=Repo(v,config);r.put('b.test.mjs',"import {it} from 'vitest';it('healthy-real-failure',()=>{throw Error('real-FAILURE')});" if case=='real-failure' else "import {it} from 'vitest';it('works',()=>{});")
 r.begin();r.run();r.hook();r.hook();r.ready();r.run(force=True);r.hook();r.finish(case)

def fatal(v,case):
 bodies={'exit':"import fs from 'node:fs';export default function(){fs.appendFileSync('../attempts','x');console.error('EXIT-service-OFFLINE');process.exit(17)}",'timeout':"import fs from 'node:fs';export default async function(){fs.appendFileSync('../attempts','x');console.error('HANG-service-OFFLINE');await new Promise(r=>setTimeout(r,60000))}",'teardown':"export default function(){return ()=>{throw Error('TEARDOWN-service-OFFLINE')}}"}
 r=Repo(v,body=bodies[case]);r.begin();r.run();r.hook();r.hook();r.finish(case)

def sessions(v):
 r=Repo(v);r.begin('first');r.begin('second');r.run();a=r.hook(session='first');b=r.hook(session='second');a2=r.hook(session='first');b2=r.hook(session='second');r.ready();r.run(force=True);c=r.hook(session='first');d=r.hook(session='second');r.finish('two-sessions',{'a':a,'b':b,'a2':a2,'b2':b2,'c':c,'d':d})

def worktrees(v):
 r=Repo(v);r.begin();peer=r.home/'peer';r.git('worktree','add','-qb','peer',str(peer));(peer/'node_modules').mkdir();(peer/'node_modules/vitest').symlink_to(VITEST,target_is_directory=True)
 # The gate is keyed by the worktree directory; both share the same daemon home.
 for path in [r.root,peer]:(path/'setup.mjs').write_text("import fs from 'node:fs';export default function(){if(process.cwd().endsWith('/repo'))throw Error('ONE-WORKTREE-OFFLINE')}")
 r.run();r.hook();old=r.root;r.root=peer;r.begin('peer');r.run();r.hook(session='peer');p=r.snapshot();r.root=old;r.finish('two-worktrees',{'peer':p})

def rollback():
 for old in ['base','stable']:
  r=Repo(old);r.begin();r.run();before=r.snapshot();r.close();r.version='candidate';r.cli('start');r.run(force=True);mid=r.snapshot();r.close();r.version=old;s=r.snapshot();r.ready();r.cli('start');r.run(force=True);after=r.snapshot();r.finish('rollback-'+old,{'before':before,'candidate':mid,'rollback':s,'recovered':after})

def loop():
 repos=[]
 for v in VERSIONS:
  r=Repo(v);r.begin();r.run();r.hook();repos.append((r,r.snapshot()))
 start=time.monotonic(); polls=[]
 for i in range(60):
  time.sleep(10)
  for r,before in repos:
   h=r.hook();polls.append({'version':r.version,'at':round(time.monotonic()-start),'hook':h,'runs':r.rows('SELECT count(*) FROM runs')})
 for r,before in repos:r.finish('ten-minute-no-loop',{'before':before,'polls':[p for p in polls if p['version']==r.version]})

try:
 for v in VERSIONS:
  for case in ['first','after-green','intermittent','setup-edit','unrelated-edit','restart']:
   try:basic(v,case)
   except Exception as e:emit({'version':v,'case':case,'exception':traceback.format_exc()})
  for case in ['two-projects','workspace','real-failure']:
   try:multi(v,case)
   except:emit({'version':v,'case':case,'exception':traceback.format_exc()})
  for case in ['exit','timeout','teardown']:
   try:fatal(v,case)
   except:emit({'version':v,'case':case,'exception':traceback.format_exc()})
  for fn in [sessions,worktrees]:
   try:fn(v)
   except:emit({'version':v,'case':fn.__name__,'exception':traceback.format_exc()})
 rollback()
 if os.environ.get('REVIEW_LOOP')=='1':loop()
finally:
 for r in LIVE:r.close()
 for h in set(r.home for r in LIVE):shutil.rmtree(h,ignore_errors=True)
