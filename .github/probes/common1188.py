import concurrent.futures as cf
import hashlib,json,os,pathlib,shutil,signal,sqlite3,statistics,subprocess as sp,tempfile,time,traceback
P=pathlib.Path;T=P(os.environ['TMPDIR']);O=T/'results';NODE=shutil.which('node');GIT=shutil.which('git')
DIST=T/'b/plugins/claude-code/dist';STABLE=T/'stable/plugins/claude-code/dist';CODEX=T/'stable/plugins/codex/seed'
BINS={k:[str(T/(k+'-squeal'))] for k in ['a','b','base']};BINS['stable']=[NODE,str(STABLE/'cli/squeal.mjs')]
PASS="import test from 'node:test';test('edit',()=>{});\n"
FAIL="import test from 'node:test';test('edit',()=>{throw Error('cold-unique-marker')});\n"
def run(cmd,root,env,inp=None,timeout=20):
 return sp.run(cmd,cwd=root,env=env,input=inp,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout)
def git(root,*args):
 r=run([GIT,*args],root,None);assert r.returncode==0,r.stderr;return r.stdout

def processes(d):
 out=sp.check_output(['ps','-axo','pid=,ppid=,command=']).decode(errors='replace');rows=[]
 for l in out.splitlines():
  a=l.strip().split(None,2)
  if len(a)==3 and str(d) in a[2] and int(a[0])!=os.getpid():rows.append((int(a[0]),int(a[1]),a[2]))
 return rows

def stop_own(d):
 for pid,ppid,cmd in processes(d):
  try:os.kill(pid,signal.SIGTERM)
  except ProcessLookupError:pass
 time.sleep(.15)
 for pid,ppid,cmd in processes(d):
  try:os.kill(pid,signal.SIGKILL)
  except ProcessLookupError:pass

def fixture():
 d=P(tempfile.mkdtemp(prefix='cold-',dir=T));root=d/'repo';root.mkdir()
 for n in ['home','tmp','run','plugin']: (d/n).mkdir()
 env={'PATH':os.environ['PATH'],'HOME':str(d/'home'),'TMPDIR':str(d/'tmp'),'XDG_RUNTIME_DIR':str(d/'run'),'GIT_NO_REPLACE_OBJECTS':'1','CLAUDE_CODE_SESSION_ATTENDED':'1','SQUEAL_RUNNER_HOST':str(DIST/'cli/squeal.mjs'),'SQUEAL_CI_DIST':str(DIST)}
 (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'node','include':['*.test.mjs']}],'baseline':{'onStart':'lookup-only'}}));(root/'x.test.mjs').write_text(PASS);(root/'package.json').write_text('{"name":"probe","private":true}');(root/'.gitignore').write_text('node_modules/\n');(root/'node_modules').mkdir()
 git(root,'init','-q');git(root,'add','.');git(root,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','seed')
 trees=[root]
 for n in [1,2]:
  path=d/('tree'+str(n));git(root,'worktree','add','-qb','probe'+str(n),str(path));(path/'node_modules').mkdir();trees.append(path)
 return d,trees,env

def hook(label,tree,env,harness,event,session):
 payload={'cwd':str(tree),'session_id':session,'hook_event_name':{'session-start':'SessionStart','session-end':'SessionEnd','post-tool-batch':'PostToolBatch','post-tool-use':'PostToolUse','user-prompt-submit':'UserPromptSubmit'}.get(event,event),'source':'startup','prompt':'edit x','tool_calls':[{'tool_name':'Edit'}],'tool_name':'Edit'}
 vars=env.copy()
 if label=='stable':
  if harness=='codex':
   cmd=[NODE,str(CODEX/'dist'/('post-tool-use.mjs' if event=='post-tool-batch' else event+'.mjs'))];vars.update(PLUGIN_ROOT=str(CODEX),PLUGIN_DATA=vars['HOME']+'/codex-data')
  else:cmd=[NODE,str(STABLE/(event+'.mjs'))];vars['CLAUDE_PLUGIN_ROOT']=str(STABLE.parent)
 else:cmd=BINS[label]+['hook',harness,event]
 start=time.monotonic();r=run(cmd,tree,vars,json.dumps(payload).encode(),timeout=8)
 return {'ms':round((time.monotonic()-start)*1000,3),'rc':r.returncode,'out':r.stdout.decode(errors='replace'),'err':r.stderr.decode(errors='replace')}

def query(db,sql,args=()):
 c=sqlite3.connect(db,timeout=.2)
 try:return c.execute(sql,args).fetchall()
 finally:c.close()

