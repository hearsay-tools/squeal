import os, sys, json, pathlib, subprocess as sp, tempfile, time, sqlite3, shutil, re, statistics, shlex
P=pathlib.Path
ROOT=P(os.environ['PRODUCT_HEAD']); OUT=P(os.environ['REVIEW_OUT']); OUT.mkdir(exist_ok=True,parents=True)
NODE=shutil.which('node'); BASE=P(os.environ['PRODUCT_BASE']); STABLE=P(os.environ['PRODUCT_STABLE'])
CMDS={'head':[str(ROOT/'rust/target/review-head')], 'base':[str(ROOT/'rust/target/review-base')], 'stable':[NODE,str(STABLE/'plugins/claude-code/dist/cli/squeal.mjs')]}
rows=open(OUT/'rows.jsonl','a',buffering=1)
def emit(v):
 s=json.dumps(v,ensure_ascii=True); rows.write(s+'\n'); print(s,flush=True)
class Repo:
 def __init__(self,side,config=None,files=None):
  self.side=side; self.home=P(tempfile.mkdtemp(prefix='r1174-',dir=os.environ['TMPDIR'])); self.root=self.home/'repo'; self.root.mkdir(); self.env={'PATH':os.environ['PATH'],'HOME':str(self.home),'TMPDIR':str(self.home),'XDG_RUNTIME_DIR':str(self.home),'GIT_NO_REPLACE_OBJECTS':'1','SQUEAL_RUNNER_HOST':str(ROOT/'plugins/claude-code/dist/cli/squeal.mjs')}; self.cmd=CMDS[side]
  self.write('.gitignore','node_modules/\n.venv/\n'); self.write('package.json','{"type":"module"}'); (self.root/'node_modules').symlink_to(ROOT/'node_modules',target_is_directory=True)
  self.write('squeal.config.json',json.dumps(config or {'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False}}))
  for f,s in (files or {'x.test.mjs':"import test from 'node:test';test('works',()=>{});"}).items(): self.write(f,s)
  self.git('init','-q'); self.git('add','.'); self.git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture')
 def write(self,path,s):
  f=self.root/path; f.parent.mkdir(parents=True,exist_ok=True); f.write_text(s)
 def git(self,*args): return sp.run(['git',*args],cwd=self.root,env=self.env,capture_output=True,check=True).stdout.decode()
 def call(self,args,state='',cwd=None,log=True,timeout=45,input=None):
  t=time.monotonic()
  try:
   p=sp.run(self.cmd+args,cwd=cwd or self.root,env=self.env,capture_output=True,text=True,input=input,timeout=timeout); code=p.returncode; out=p.stdout; err=p.stderr
  except sp.TimeoutExpired as e: code=124; out=str(e.stdout); err=str(e.stderr)
  v={'side':self.side,'state':state,'cwd':os.path.relpath(cwd or self.root,self.root),'args':args,'code':code,'ms':round((time.monotonic()-t)*1000,3),'out':out,'err':err}
  if log: emit(v)
  return v
 def matrix(self,state,path='x.test.mjs',wait=60):
  for args in [['status',path],['status','--json',path],['status','--wait='+str(wait),path],['status','--json','--wait='+str(wait),path],['status','--json'],['status'],['checks'],['checks','--json'],['why',path],['why',path,'--json'],['retry',path],['run','tests',path,'--wait='+str(wait)],['run','tests',path,'--wait='+str(wait),'--json']]: self.call(args,state)
 def close(self):
  self.call(['stop','--until-start'],'cleanup',log=False); shutil.rmtree(self.home,ignore_errors=True)
def states(side):
 r=Repo(side,files={'lib.mjs':'export const value=1;','x.test.mjs':"import test from 'node:test';import {value} from './lib.mjs';test('works',()=>{if(value!==1)throw Error('wrong')});"})
 try:
  r.matrix('fresh'); assert r.call(['warmup'],'warmup',timeout=120)['code']==0;  r.matrix('passing')
  for state,editpath,content in [('edited-not-compared','x.test.mjs',"import test from 'node:test';test('works',()=>{throw Error('changed')});"),('failing-then-edited','x.test.mjs',"import test from 'node:test';test('works',()=>{}); //fixed")]:
   db=sqlite3.connect(r.root/'.git/squeal/store.sqlite',timeout=2); db.execute('BEGIN IMMEDIATE'); r.write(editpath,content)
   r.matrix(state,wait=0)
   r.call(['status','--json','--wait=100','--check','works','x.test.mjs'],state+'-focused')
   db.rollback(); db.close(); r.call(['status','--wait=20000','x.test.mjs'],'settled-'+state); r.matrix('failing' if 'not-compared' in state else 'passing-fixed')
  r.write('x.test.mjs',"import test from 'node:test';test('works',async()=>{await new Promise(r=>setTimeout(r,4000));});")
  r.matrix('compared-waiting',wait=5); r.matrix('running',wait=5); r.call(['status','--wait=20000','x.test.mjs'],'running-settled')
  r.call(['stop','--until-start'],'no-daemon-stop'); r.matrix('no-daemon'); r.write('x.test.mjs',"import test from 'node:test';test('works',()=>{}); //offline"); r.matrix('offline-edited')
  r.call(['start'],'restart'); r.call(['status','--wait=20000','x.test.mjs'],'restart-settled')
  (r.root/'x.test.mjs').unlink(); r.matrix('deleted-file')
  r.git('worktree','add','-qb','second',str(r.home/'linked'))
  r.matrix('second-worktree')
  for args in [['warmup'],['status','--json','x.test.mjs'],['status','x.test.mjs'],['checks'],['why','x.test.mjs'],['retry','x.test.mjs'],['run','tests','x.test.mjs','--wait=100']]: r.call(args,'linked-worktree',cwd=r.home/'linked',timeout=120)
  r.call(['stop','--until-start'],'linked-stop',cwd=r.home/'linked')
 finally:r.close()
def names(side):
 cases=[
 ('node-custom',{'nodeTest':[{'name':'app','cwd':'app','include':['**/*.check.mjs'],'exclude':['**/skip*']}]},'app/reader.check.mjs',['app/skip.check.mjs','app/helper.mjs','outside.check.mjs','app/skip2.check.mjs']),
 ('node-multidot',{'nodeTest':[{'name':'app','include':['**/*.node.*.ts'],'exclude':['**/skip*']}]},'reader.node.unit.ts',['skip.node.unit.ts','helper.ts','skip2.node.unit.ts']),
 ('node-projects',{'nodeTest':[{'name':'one','cwd':'one','include':['*.test.mjs']},{'name':'two','cwd':'two','include':['reader.test.mjs']} ]},'two/reader.test.mjs',['one/same.test.mjs','two/same.test.mjs','two/source.mjs']),
 ('vitest-custom',{},'reader.case.mjs',['skip.case.mjs','thing.spec.mjs','helper.mjs','__tests__/helper.mjs','in.source.ts']),
 ('vitest-exclude',{'vitest':{'exclude':['fixtures/**']}},'reader.test.mjs',['fixtures/data.json','ignored.spec.tsx','many.dots.lib.test.mts','helper.ts']),
 ('vitest-broken',{'nodeTest':[{'name':'node','include':['reader.test.mjs']}]},'reader.test.mjs',['missing.spec.mjs','helper.mjs']),
 ('pytest-custom',{'pytest':[{'name':'py','include':['**/*_case.py'],'exclude':['skip*']}], 'inputs':{'reader_case.py':['skip_case.py','helper.py','skip2_case.py']}},'reader_case.py',['skip_case.py','helper.py','skip2_case.py']),
 ]
 for name,cfg,reader,paths in cases:
  cfg={'coverage':{'enabled':False},**cfg}; files={p:('export const value=1;' if p.endswith(('.mjs','.mts','.tsx','.ts')) else ('{}' if p.endswith('.json') else 'value=1\n')) for p in paths}
  readpaths=paths[:-1] if name not in ['node-projects','vitest-exclude'] else paths
  imports=''.join('import '+json.dumps('./'+os.path.relpath(p,str(P(reader).parent)))+';' for p in readpaths if not p.endswith('.json'))
  if name.startswith('vitest') and name!='vitest-broken': files[reader]=imports+"import {it} from 'vitest';it('works',()=>{});"
  elif name.startswith('pytest'):files[reader]='def test_works(): assert True\n'
  else:files[reader]=imports+"import test from 'node:test';test('works',()=>{});"
  if name=='node-projects': files['one/same.test.mjs']="import test from 'node:test';test('one',()=>{});"
  if name=='vitest-custom':
   files['in.source.ts']="export const value=1;if(import.meta.vitest){const {it}=import.meta.vitest;it('inside',()=>{})}"
   files['vitest.config.mjs']="export default {test:{include:['reader.case.mjs'],includeSource:['in.source.ts']}};"
  if name=='vitest-exclude':files['vitest.config.mjs']="export default {test:{include:['reader.test.mjs']}};"
  if name=='vitest-broken': files['vitest.config.mjs']="throw Error('cannot list');"
  if name=='pytest-custom': files['pytest.ini']='[pytest]\npython_files = *_case.py\n'
  r=Repo(side,cfg,files)
  try:
   if name=='pytest-custom':
    p=sp.run([sys.executable,'-m','venv',str(r.root/'.venv'),'--system-site-packages'],capture_output=True); sp.run([str(r.root/'.venv/bin/python'),'-m','pip','install','pytest'],check=True,capture_output=True); cfg['pytest'][0]['python']='.venv/bin/python'; r.write('squeal.config.json',json.dumps(cfg))
   r.call(['warmup'],name+'-warmup',timeout=120)
   r.matrix(name+'-listed',reader)
   for path in paths:r.matrix(name+'-'+path,path,wait=200)
  finally:r.close()
def subfolders(side):
 file='pkg one/--odd name.test.mjs'; config={'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False}}
 r=Repo(side,config,{file:"import test from 'node:test';test('works',()=>{});"})
 try:
  for d in ['sub','sibling','folder space','pkg one']: (r.root/d).mkdir(exist_ok=True)
  r.call(['start'],'sub-start')
  r.git('worktree','add','-qb','linked',str(r.home/'linked'))
  r.call(['start'],'linked-start',cwd=r.home/'linked')
  for wd in [r.root,r.root/'sub',r.root/'sibling',r.root/'folder space',r.root/'pkg one',r.home/'linked'/'pkg one']:
   target=wd.parents[0]/'--no' if False else (r.home/'linked'/file if 'linked' in wd.parts else r.root/file)
   rel=os.path.relpath(target,wd); rel='./'+rel if rel.startswith('-') else rel
   # Fresh lookup-only state exposes a remedy for this file. Force no result at a new key.
   target.write_text(target.read_text()+'\n// '+str(time.time_ns()))
   for args in [['status','--json',rel],['status','--full',rel],['status','--wait=2000',rel],['retry',rel],['checks'],['why',rel],['run','tests',rel,'--wait=20000']]:
    row=r.call(args,'subfolders',cwd=wd)
    text=row['out']+'\n'+row['err']; commands=[]
    try:
     v=json.loads(row['out'])
     for f in v.get('selection',{}).get('testFiles',[]):
      if f.get('command'):commands.append(f['command'])
    except:pass
    commands+=re.findall(r'`(squeal (?:retry|status|run|why|proof|code) [^`]+)`',text)
    commands+=re.findall(r'(squeal status --wait 60000 (?:\x27[^\x27]*\x27|[^;\n]+?)) waits',text)
    for c in dict.fromkeys(commands):
     if '<' in c:continue
     words=shlex.split(c)
     r.call(words[1:],'paste:'+c,cwd=wd,timeout=90)
  r.call(['stop','--until-start'],'linked-stop',cwd=r.home/'linked')
 finally:r.close()
def cost():
 rs={s:Repo(s,{'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False}},{f't{i}.test.mjs':"import test from 'node:test';test('works',()=>{});" for i in range(2000)}) for s in ['base','head']}
 try:
  for s,r in rs.items():
   assert r.call(['start'],'cost-start')['code']==0; assert r.call(['status','--wait=20000','t0.test.mjs'],'cost-first')['code']==0
   r.call(['hook','claude-code','session-start'],'cost-register',input=json.dumps({'session_id':'review1174','cwd':str(r.root),'hook_event_name':'SessionStart','source':'startup','transcript_path':str(r.home/'session.jsonl')}))
  for n in range(30):
   for s in (['base','head'] if n%2==0 else ['head','base']):
    r=rs[s]; r.write('t0.test.mjs',"import test from 'node:test';test('works',()=>{}); //"+str(n))
    r.call(['status','--json','t0.test.mjs'],'cost-named-'+str(n))
    r.call(['status','--json'],'cost-global-'+str(n))
    for hook,event in [('pre-tool-use','PreToolUse'),('post-tool-batch','PostToolBatch')]:
     payload={'session_id':'review1174','cwd':str(r.root),'hook_event_name':event,'tool_name':'Read','tool_input':{'file_path':str(r.root/'t0.test.mjs')},'tool_calls':[{'tool_name':'Read','tool_input':{'file_path':str(r.root/'t0.test.mjs')}}]}
     r.call(['hook','claude-code',hook],'cost-'+hook+'-'+str(n),input=json.dumps(payload))
    r.call(['status','--wait=20000','t0.test.mjs'],'cost-settle-'+str(n),log=False)
 finally:
  for r in rs.values():r.close()
if __name__=='__main__':
 emit({'node':sp.check_output([NODE,'--version'],text=True).strip(),'head':os.environ.get('HEAD_SHA'),'invariants':'unseen files never current; remedies resolve at caller; unlisted tests never pass through readers; sources unchanged'})
 for side in ['base','head','stable']:
  for fn in [states,names,subfolders]:
   try:fn(side)
   except Exception as e:emit({'side':side,'error':str(e),'phase':fn.__name__})
 cost()
