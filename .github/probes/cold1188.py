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
 (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'node','include':['*.test.mjs']}],'baseline':{'onStart':'lookup-only'}}));(root/'x.test.mjs').write_text(PASS)
 git(root,'init','-q');git(root,'add','.');git(root,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','seed')
 trees=[root]
 for n in [1,2]:
  path=d/('tree'+str(n));git(root,'worktree','add','-qb','probe'+str(n),str(path));trees.append(path)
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

def cold(spec):
 label,seconds,harness,count,ended,killed=spec
 x=dict(label=label,hold=seconds,harness=harness,worktrees=count,ended=ended,killed=killed);d=None;lock=None
 try:
  d,trees,env=fixture();db=trees[0]/'.git/squeal/store.sqlite'
  # Prime the real store and baseline ledgers with shipping hooks in the isolated clone.
  prime=hook(label,trees[0],env,harness,'session-start','earlier');x['prime']=prime
  by=time.monotonic()+25
  while not db.exists() and time.monotonic()<by:time.sleep(.1)
  if not db.exists():x['setup']='no store';return x
  for tree in trees[1:count]:hook(label,tree,env,harness,'session-start','earlier-'+tree.name)
  time.sleep(2);stop_own(d)
  c=sqlite3.connect(db,timeout=5);c.execute("DELETE FROM meta WHERE key='dev.upgrade.032-1108'");c.execute("INSERT OR REPLACE INTO meta VALUES('remote-machine:old','{}')");c.commit();c.close()
  lock=sqlite3.connect(db,timeout=5);lock.execute('BEGIN IMMEDIATE');began=time.monotonic()
  starts=[hook(label,tree,env,harness,'session-start','waiting-'+str(n)) for n,tree in enumerate(trees[:count])];x['start']=starts
  for tree in trees[:count]: (tree/'x.test.mjs').write_text(FAIL)
  if ended:x['end']=hook(label,trees[count-1],env,harness,'session-end','waiting-'+str(count-1))
  if killed:
   x['killed_processes']=processes(d);stop_own(d)
   x['restart_hook']=hook(label,trees[0],env,harness,'user-prompt-submit','waiting-0')
  time.sleep(max(0,seconds-(time.monotonic()-began)));lock.rollback();lock.close();lock=None
  by=time.monotonic()+25;told={str(n):[] for n in range(count)}
  while time.monotonic()<by:
   time.sleep(1)
   for n,tree in enumerate(trees[:count]):
    if ended and n==count-1:continue
    out=hook(label,tree,env,harness,'post-tool-use' if harness=='codex' else 'post-tool-batch','waiting-'+str(n))
    if 'cold-unique-marker' in out['out']:told[str(n)].append(out['out'])
   if all(told[str(n)] for n in range(count-(1 if ended else 0))):break
  # Two more polls establish nonduplication after first telling.
  for _ in range(2):
   time.sleep(1)
   for n,tree in enumerate(trees[:count-(1 if ended else 0)]):
    out=hook(label,tree,env,harness,'post-tool-use' if harness=='codex' else 'post-tool-batch','waiting-'+str(n))
    if 'cold-unique-marker' in out['out']:told[str(n)].append(out['out'])
  x['told_counts']={k:len(v) for k,v in told.items()};x['told']=told
  x['consumers']=query(db,'SELECT session_id,agent_id FROM consumers')
  x['upgrade_mark']=query(db,"SELECT value FROM meta WHERE key='dev.upgrade.032-1108'")
  x['failed_results']=query(db,"SELECT worktree_id,revision FROM results WHERE outcome='fail'")
  # Read-only rollback views on the prepared store. A later hook owns any intentional start.
  x['rollback_views']={k:run(BINS[k]+['status','--json'],trees[0],env,timeout=10).returncode for k in ['base','stable']}
 except Exception as e:x['error']=repr(e);x['traceback']=traceback.format_exc()
 finally:
  if lock:lock.rollback();lock.close()
  if d:stop_own(d);shutil.rmtree(d,ignore_errors=True)
 return x

specs=[]
for label in ['a','b','base','stable']:
 for seconds in [35,100]:
  for harness in ['claude-code','codex']:
   specs.append((label,seconds,harness,3,False,False))
# Ended-session and owner-death coverage are separate, so they cannot mask normal retention.
for label in ['a','b']:
 for ended,killed in [(True,False),(False,True)]:specs.append((label,35,'claude-code',3,ended,killed))
rows=[]
with cf.ThreadPoolExecutor(max_workers=4) as pool,open(O/'cold.jsonl','w') as f:
 for x in pool.map(cold,specs):rows.append(x);f.write(json.dumps(x)+'\n');f.flush();print(json.dumps(x),flush=True)
(O/'cold.json').write_text(json.dumps(rows,indent=2))
# Ordinary ready starts: 30 paired hooks on the same live fixture, no forced reset.
ordinary=[]
for label in ['base','a','b','stable']:
 d,trees,env=fixture()
 try:
  hook(label,trees[0],env,'claude-code','session-start','prime');time.sleep(2)
  for n in range(30):ordinary.append(dict(label=label,round=n,**hook(label,trees[0],env,'claude-code','session-start','ordinary-'+str(n))))
 finally:stop_own(d);shutil.rmtree(d,ignore_errors=True)
(O/'ordinary.json').write_text(json.dumps(ordinary,indent=2));print('ORDINARY',json.dumps({k:statistics.median(r['ms'] for r in ordinary if r['label']==k) for k in BINS}))
