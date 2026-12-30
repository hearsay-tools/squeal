"""Throwaway S5 public-command comparison; uses isolated test data only."""
import argparse,json,os,shutil,subprocess,tempfile,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('stable');p.add_argument('beta');p.add_argument('out');a=p.parse_args()
base=Path(tempfile.mkdtemp(prefix='messages-',dir=os.environ['TMPDIR']));out=Path(a.out);out.mkdir(parents=True,exist_ok=True)
allrows=[]
try:
 for side,entry in [('stable',a.stable),('beta',a.beta)]:
  home=base/side/'home';tmp=base/side/'tmp';root=base/side/'repo'
  for d in [home,tmp,root,home/'run']:d.mkdir(parents=True,exist_ok=True)
  env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),'XDG_RUNTIME_DIR':str(home/'run'),'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),'XDG_DATA_HOME':str(home/'data'),'LANG':'C.UTF-8','GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','CLAUDE_PLUGIN_DATA':str(home/'plugin')}
  env['CLAUDE_PLUGIN_ROOT']=str(Path(entry).resolve().parents[2] if side=='stable' else Path(entry).resolve().parents[1])
  os.chmod(home/'run',0o700)
  cmd=['node',str(Path(entry).resolve())] if side=='stable' else [str(Path(entry).resolve())]
  def call(label,args,stdin=None,timeout=25,override=None):
   try:
    r=subprocess.run((override or cmd)+args,cwd=root,env=env,input=stdin,text=True,capture_output=True,timeout=timeout)
    code,stdout,stderr=r.returncode,r.stdout,r.stderr
   except subprocess.TimeoutExpired as e:
    code='timeout';stdout=str(e.stdout or '');stderr=str(e.stderr or '')
   def scrub(s):return s.replace(str(base),'<fixture>').replace(str(Path(entry).resolve()),'<entry>')
   row={'side':side,'label':label,'args':args,'code':code,'stdout':scrub(stdout),'stderr':scrub(stderr)};allrows.append(row);print(json.dumps(row),flush=True);return row
  def hook(label):
   data=json.dumps({'session_id':'messages','cwd':str(root),'hook_event_name':'PostToolBatch','tool_calls':[{'tool_name':'Edit'}]})
   return call(label,[] if side=='stable' else ['hook','claude-code','post-tool-batch'],data,override=['node',str(Path(entry).resolve().parent.parent/'post-tool-batch.mjs')] if side=='stable' else None)
  def git(*args):subprocess.run(['git',*args],cwd=root,env=env,check=True,capture_output=True)
  git('init','-qb','main');git('config','user.name','Probe');git('config','user.email','probe@example.invalid')
  (root/'package.json').write_text('{"name":"probe","private":true}')
  config={'nodeTest':[{'name':'unit','include':['*.test.cjs']}],'coverage':{'enabled':True},'complexity':{'enabled':True},'baseline':{'onStart':'lookup-only'}}
  (root/'squeal.config.json').write_text(json.dumps(config))
  (root/'x.cjs').write_text('exports.f=()=>1;\n')
  (root/'x.test.cjs').write_text("require('node:test')('one',()=>require('node:assert/strict').equal(require('./x.cjs').f(),1));\n")
  git('add','.');git('commit','-qm','fixture')
  try:
   # First run code without a daemon: its completed result must be kept for later reuse.
   (root/'x.cjs').write_text('exports.f=()=>2;\n')
   (root/'x.test.cjs').write_text("require('node:test')('one',()=>require('node:assert/strict').equal(require('./x.cjs').f(),2));\n")
   for n in [1,2]:call('code-'+str(n),['code','--base','HEAD','--group','tests','--test','x.test.cjs','--json'])
   call('start',['start'])
   smoke=call('smoke',['run','--all','--wait','12000'])
   status=call('smoke-status',['status','--full','--json'])
   snap=json.loads(status['stdout']);assert snap['available'] and smoke['code']==0,(side,smoke,status)
   current=snap.get('counts',{}).get('current',0)
   print('SMOKE_EXECUTED '+side,flush=True)
   # Register after a real warm result. A normal edit then stalls beyond stable's 60s floor.
   data=json.dumps({'session_id':'messages','cwd':str(root),'hook_event_name':'SessionStart','source':'startup'})
   call('register',[] if side=='stable' else ['hook','claude-code','session-start'],data,override=['node',str(Path(entry).resolve().parent.parent/'session-start.mjs')] if side=='stable' else None)
   prompt=json.dumps({'session_id':'messages','cwd':str(root),'hook_event_name':'UserPromptSubmit','prompt':'edit the test'})
   call('prompt',[] if side=='stable' else ['hook','claude-code','user-prompt-submit'],prompt,override=['node',str(Path(entry).resolve().parent.parent/'user-prompt-submit.mjs')] if side=='stable' else None)
   (root/'x.test.cjs').write_text("require('node:test')('one',async()=>{await new Promise(r=>setTimeout(r,95000));require('node:assert/strict').equal(require('./x.cjs').f(),2)});\n")
   time.sleep(68);hook('late-after-overrun');call('overrun-status',['status','--full','--json'])
   # A named wait while that edit still runs is a real incomplete wait.
   call('named-incomplete',['status','--wait','100','x.test.cjs','--json'])
  finally:call('stop',['stop'])
finally:
 (out/'observations.json').write_text(json.dumps(allrows,indent=2)+'\n');shutil.rmtree(base)
